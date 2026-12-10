using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Runtime.CompilerServices;
using System.Text;
using HarmonyLib;
using MelonLoader;
using UnityEngine;
using RythmFun.Magical;

[assembly: MelonInfo(typeof(MagicalPerformance), "RythmFun Magical Performance", "1.0.0", "Local mod")]
[assembly: MelonGame("sega-interactive", "Sinmai")]

public sealed class MagicalPerformance : MelonMod
{
    sealed class ReferenceComparer : IEqualityComparer<Fx.FX_Controler>
    {
        public bool Equals(Fx.FX_Controler a, Fx.FX_Controler b) { return object.ReferenceEquals(a, b); }
        public int GetHashCode(Fx.FX_Controler obj) { return RuntimeHelpers.GetHashCode(obj); }
    }

    sealed class Effect
    {
        public Family Family;
        public Fx.FX_Controler Controller;
        public ParticleSnapshot[] Particles;
        Level applied = Level.Original;
        public void Apply(Level level)
        {
            if (applied == level) return;
            foreach (var particle in Particles) particle.Apply(level);
            if (level == Level.Off && Controller != null)
            {
                Controller.Stop();
                foreach (var particle in Particles) particle.StopAndClear();
            }
            applied = level;
        }
    }

    static readonly Dictionary<Fx.FX_Controler, Effect> Effects = new Dictionary<Fx.FX_Controler, Effect>(new ReferenceComparer());
    static readonly string[] Labels = { "Fuegos artificiales centrales", "Destellos de tap", "Destellos de EX", "Partículas de hold", "Liberación de hold", "Destellos de break", "Partículas de touch", "Destello central" };
    static readonly string[] LevelLabels = { "Original", "Reducido", "Apagado" };
    static SettingsSession session;
    static bool ready, anyOff;
    static int registrations;
    HarmonyLib.Harmony patches;
    string configPath, message = "";
    bool visible;
    GUIStyle labelStyle, buttonStyle, titleStyle, toggleStyle;
    Rect panel = new Rect(24, 40, 650, 820);

    public override void OnLateInitializeMelon()
    {
        try
        {
#pragma warning disable 618
            configPath = Path.Combine(MelonUtils.GameDirectory, "UserData", "RythmFun.MagicalPerformance.ini");
#pragma warning restore 618
            session = new SettingsSession(File.Exists(configPath) ? Settings.Parse(File.ReadAllText(configPath)) : new Settings());
            // Validate every target before applying any patch. No edits to game assemblies.
            var touch = Require(typeof(Monitor.TouchEffect), "SetUpParticle", new[] { typeof(int) });
            var fireworks = Require(typeof(Monitor.TapCEffect), "SetUpParticle", new[] { typeof(int) });
            var play = Require(typeof(Fx.FX_Controler), "Play", Type.EmptyTypes);
            var update = Require(typeof(Fx.FX_Controler), "Update", Type.EmptyTypes);
            var start = Require(typeof(Process.GameProcess), "OnStart", Type.EmptyTypes);
            var release = Require(typeof(Process.GameProcess), "OnRelease", Type.EmptyTypes);
            RequireField(typeof(Fx.FX_Controler), "_particleRoot", typeof(GameObject));
            RequireField(typeof(Monitor.TouchEffect), "_particleControler", typeof(Fx.FX_Mai2_Note_Color[]));
            RequireField(typeof(Monitor.TapCEffect), "_particleControler", typeof(Fx.FX_Mai2_Note_Color));
            patches = new HarmonyLib.Harmony("local.rythmfun.magical-performance");
            Patch(touch, "TouchReady", false);
            Patch(fireworks, "FireworksReady", false);
            Patch(play, "BeforePlay", true);
            Patch(update, "BeforeUpdate", true);
            Patch(start, "SongStart", true);
            Patch(release, "SongEnd", false);
            ready = true;
            UpdateOffFlag();
            if (!File.Exists(configPath)) Save(session.Requested);
            MelonLogger.Msg("Magical Performance ready: F8 panel; 8 decorative effect families; no resolution changes or FPS telemetry.");
        }
        catch (Exception e)
        {
            ready = false;
            if (patches != null) patches.UnpatchSelf();
            MelonLogger.Error("Magical Performance disabled; native effects retained: " + e);
        }
    }

    static MethodInfo Require(Type type, string name, Type[] arguments)
    {
        var method = AccessTools.DeclaredMethod(type, name, arguments);
        if (method == null || method.ReturnType != typeof(void)) throw new MissingMethodException(type.FullName, name);
        return method;
    }
    static void RequireField(Type type, string name, Type fieldType)
    {
        var field = AccessTools.Field(type, name);
        if (field == null || field.FieldType != fieldType) throw new MissingFieldException(type.FullName, name);
    }
    void Patch(MethodInfo target, string hook, bool prefix)
    {
        var patch = new HarmonyMethod(typeof(MagicalPerformance).GetMethod(hook, BindingFlags.Public | BindingFlags.Static));
        if (prefix) patches.Patch(target, prefix: patch);
        else patches.Patch(target, postfix: patch);
    }

    public static void TouchReady(Fx.FX_Mai2_Note_Color[] ____particleControler)
    {
        if (!ready || ____particleControler == null || ____particleControler.Length != 7) return;
        try { for (int i = 0; i < 7; i++) Register(____particleControler[i], Policy.FamilyForIndex(i)); }
        catch (Exception e) { Disable(e); }
    }
    public static void FireworksReady(Fx.FX_Mai2_Note_Color ____particleControler)
    {
        if (!ready) return;
        try { Register(____particleControler, Family.Fireworks); }
        catch (Exception e) { Disable(e); }
    }
    static void Register(Fx.FX_Controler controller, Family family)
    {
        if (controller == null || Effects.ContainsKey(controller)) return;
        // Including inactive children is important: native Initialize only enumerates active ones.
        var particles = controller.GetComponentsInChildren<ParticleSystem>(true);
        var snapshots = new ParticleSnapshot[particles.Length];
        for (int i = 0; i < particles.Length; i++) snapshots[i] = new ParticleSnapshot(particles[i]);
        var effect = new Effect { Family = family, Controller = controller, Particles = snapshots };
        Effects.Add(controller, effect);
        effect.Apply(session.Active.GetLevel(family));
        if (++registrations % 64 == 0) Prune();
    }

    public static bool BeforePlay(Fx.FX_Controler __instance, GameObject ____particleRoot)
    {
        if (!ready || !anyOff) return true;
        Effect effect;
        if (!Effects.TryGetValue(__instance, out effect) || session.Active.GetLevel(effect.Family) != Level.Off) return true;
        // Apply(Off) already stopped/cleared it. Usually there is nothing to do per hit.
        // If another native path activated the inner root, stop it again for pool cleanup.
        if (____particleRoot != null && ____particleRoot.activeSelf)
        {
            __instance.Stop();
            foreach (var particle in effect.Particles) particle.StopAndClear();
        }
        return false;
    }
    public static bool BeforeUpdate(Fx.FX_Controler __instance, GameObject ____particleRoot)
    {
        if (!ready || !session.Active.Enabled || !session.Active.OptimizeIdle || ____particleRoot == null) return true;
        // Native Update has no other side effects when its root is already inactive.
        if (____particleRoot.activeSelf) return true;
        return Policy.ShouldRunIdleUpdate(true, true, Effects.ContainsKey(__instance), false);
    }
    public static void SongStart() { if (ready) session.BeginSong(); }
    public static void SongEnd()
    {
        if (!ready) return;
        session.EndSong();
        ApplyActive();
    }
    static void UpdateOffFlag()
    {
        anyOff = false;
        for (int i = 0; i < 8; i++) if (session.Active.GetLevel((Family)i) == Level.Off) anyOff = true;
    }
    static void ApplyActive()
    {
        Prune();
        UpdateOffFlag();
        foreach (var effect in Effects.Values) effect.Apply(session.Active.GetLevel(effect.Family));
    }
    static void Prune()
    {
        // Only on setup batches, scene changes or settings changes, never per frame/hit.
        var dead = new List<Fx.FX_Controler>();
        foreach (var pair in Effects) if (pair.Key == null) dead.Add(pair.Key);
        foreach (var key in dead) Effects.Remove(key);
    }

    static void Disable(Exception error)
    {
        ready = false;
        foreach (var effect in Effects.Values)
            try { if (effect.Controller != null) effect.Apply(Level.Original); } catch { }
        Effects.Clear();
        // Keep harmless guards installed until shutdown: all return native behavior when !ready.
        MelonLogger.Error("Magical Performance disabled; decorative settings restored: " + error);
    }

    public override void OnSceneWasLoaded(int buildIndex, string sceneName) { if (ready) Prune(); }
    public override void OnUpdate()
    {
        if (ready && Input.GetKeyDown(KeyCode.F8)) visible = !visible;
    }
    void Save(Settings settings)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(configPath));
        string temporary = configPath + ".tmp";
        File.WriteAllText(temporary, settings.Serialize(), new UTF8Encoding(false));
        if (File.Exists(configPath)) File.Replace(temporary, configPath, null);
        else File.Move(temporary, configPath);
    }
    void Request(Settings settings)
    {
        try
        {
            Save(settings); // A failed save must not silently change the active configuration.
            session.Request(settings);
            if (!session.InSong) ApplyActive();
            message = session.Pending ? "Guardado. Se aplicará al salir de la canción." : "Guardado y aplicado.";
        }
        catch (Exception e) { message = "No se pudo guardar: " + e.Message; MelonLogger.Warning(message); }
    }

    public override void OnGUI()
    {
        if (!ready || !visible) return;
        if (labelStyle == null)
        {
            labelStyle = new GUIStyle(GUI.skin.label) { fontSize = 19, wordWrap = true };
            titleStyle = new GUIStyle(labelStyle) { fontSize = 24, fontStyle = FontStyle.Bold };
            buttonStyle = new GUIStyle(GUI.skin.button) { fontSize = 18 };
            toggleStyle = new GUIStyle(GUI.skin.toggle) { fontSize = 19 };
        }
        var oldMatrix = GUI.matrix;
        float scale = Mathf.Min(1.6f, Mathf.Min(Screen.width / 720f, Screen.height / 900f));
        GUI.matrix = Matrix4x4.TRS(Vector3.zero, Quaternion.identity, new Vector3(scale, scale, 1));
        panel = GUI.Window(189125, panel, DrawPanel, "RythmFun • Magical Performance");
        GUI.matrix = oldMatrix;
    }
    void DrawPanel(int id)
    {
        GUILayout.Space(12);
        GUILayout.Label("Efectos de maimai", titleStyle);
        GUILayout.Label("Resolución y notas intactas. F8 abre/cierra este panel.", labelStyle);
        GUILayout.Space(12);
        var requested = session.Requested;
        bool enabled = GUILayout.Toggle(requested.Enabled, " Activar ajustes del mod", toggleStyle, GUILayout.Height(32));
        if (enabled != requested.Enabled) { var next = requested.Clone(); next.Enabled = enabled; Request(next); }
        bool optimize = GUILayout.Toggle(requested.OptimizeIdle, " Evitar trabajo en efectos inactivos", toggleStyle, GUILayout.Height(32));
        if (optimize != requested.OptimizeIdle) { var next = session.Requested.Clone(); next.OptimizeIdle = optimize; Request(next); }
        GUILayout.Space(10);
        for (int i = 0; i < Labels.Length; i++)
        {
            GUILayout.BeginHorizontal();
            GUILayout.Label(Labels[i], labelStyle, GUILayout.Width(355), GUILayout.Height(38));
            Level level = session.Requested.Levels[i];
            if (GUILayout.Button(LevelLabels[(int)level], buttonStyle, GUILayout.Width(220), GUILayout.Height(36)))
            { var next = session.Requested.Clone(); next.Levels[i] = (Level)(((int)level + 1) % 3); Request(next); }
            GUILayout.EndHorizontal();
        }
        GUILayout.Space(10);
        GUILayout.Label("Reducido: mitad de emisión y límite de partículas. Apagado: evita su reproducción y detiene las partículas.", labelStyle);
        GUILayout.Label(session.Pending ? "Cambios pendientes hasta salir de la canción." : message, labelStyle, GUILayout.Height(54));
        GUILayout.BeginHorizontal();
        if (GUILayout.Button("Restaurar originales", buttonStyle, GUILayout.Height(38))) Request(new Settings());
        if (GUILayout.Button("Cerrar (F8)", buttonStyle, GUILayout.Height(38))) visible = false;
        GUILayout.EndHorizontal();
        GUI.DragWindow(new Rect(0, 0, 650, 22));
    }

    public override void OnDeinitializeMelon()
    {
        ready = false;
        foreach (var effect in Effects.Values) if (effect.Controller != null) effect.Apply(Level.Original);
        Effects.Clear();
        if (patches != null) patches.UnpatchSelf();
    }
}
