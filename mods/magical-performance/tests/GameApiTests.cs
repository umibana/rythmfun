using System;
using System.Linq;
using Mono.Cecil;
using Mono.Cecil.Cil;

public static class GameApiTests
{
    static int checks;
    static void Check(bool condition, string message)
    { checks++; if (!condition) throw new Exception(message); }
    static TypeDefinition Type(AssemblyDefinition assembly, string name)
    { return assembly.MainModule.Types.Single(t => t.FullName == name); }
    static MethodDefinition Method(TypeDefinition type, string name, params string[] arguments)
    {
        var method = type.Methods.Single(m => m.Name == name && m.Parameters.Select(p => p.ParameterType.FullName).SequenceEqual(arguments));
        Check(method.ReturnType.FullName == "System.Void", type.FullName + "." + name + " must return void");
        return method;
    }
    static void Field(TypeDefinition type, string name, string expected)
    { Check(type.Fields.Single(f => f.Name == name).FieldType.FullName == expected, "Field mismatch: " + type.FullName + "." + name); }
    static bool Calls(MethodDefinition method, string expected)
    { return method.Body.Instructions.Any(i => i.Operand is MethodReference && ((MethodReference)i.Operand).FullName == expected); }

    public static int Main(string[] args)
    {
        try
        {
            using (var game = AssemblyDefinition.ReadAssembly(args[0]))
            using (var mod = AssemblyDefinition.ReadAssembly(args[1]))
            {
                var controller = Type(game, "Fx.FX_Controler");
                Field(controller, "_particleRoot", "UnityEngine.GameObject");
                Field(controller, "_particles", "UnityEngine.ParticleSystem[]");
                Method(controller, "Play"); Method(controller, "Stop");
                var update = Method(controller, "Update");
                // Pin the safety assumption behind skipping already-inactive roots:
                // this exact game method only scans isPlaying and deactivates the root.
                var updateCalls = update.Body.Instructions.Where(i => i.Operand is MethodReference).Select(i => ((MethodReference)i.Operand).FullName).ToArray();
                var expectedCalls = new[] {
                    "System.Boolean UnityEngine.Object::op_Inequality(UnityEngine.Object,UnityEngine.Object)",
                    "System.Boolean UnityEngine.ParticleSystem::get_isPlaying()",
                    "System.Void UnityEngine.GameObject::SetActive(System.Boolean)"
                };
                Check(updateCalls.SequenceEqual(expectedCalls), "Native FX Update changed; recheck idle optimization safety");
                var isStop = controller.Methods.Single(m => m.Name == "IsStop");
                Check(Calls(isStop, "System.Boolean UnityEngine.GameObject::get_activeSelf()"), "Native pooling must consult root activation");
                var touch = Type(game, "Monitor.TouchEffect");
                Method(touch, "SetUpParticle", "System.Int32");
                Field(touch, "_particleControler", "Fx.FX_Mai2_Note_Color[]");
                var playParticles = Method(touch, "PlayParticles", "System.Int32", "Fx.FX_Mai2_Note_Color/FxColor");
                Check(Calls(playParticles, "System.Void Fx.FX_Controler::Play()"), "Touch playback no longer uses guarded FX controller");
                var fire = Type(game, "Monitor.TapCEffect");
                Method(fire, "SetUpParticle", "System.Int32");
                Field(fire, "_particleControler", "Fx.FX_Mai2_Note_Color");
                Method(Type(game, "Process.GameProcess"), "OnStart");
                Method(Type(game, "Process.GameProcess"), "OnRelease");
                // Every emitted patch callback exists in the actual build.
                var entry = Type(mod, "MagicalPerformance");
                foreach (string callback in new[] { "TouchReady", "FireworksReady", "BeforePlay", "BeforeUpdate", "SongStart", "SongEnd" })
                    Check(entry.Methods.Any(m => m.Name == callback && m.IsPublic && m.IsStatic), "Missing patch callback " + callback);
                // No resolution/FPS/quality overrides can slip into this standalone artifact.
                foreach (var type in mod.MainModule.Types)
                    foreach (var method in type.Methods.Where(m => m.HasBody))
                        foreach (var instruction in method.Body.Instructions)
                        {
                            var called = instruction.Operand as MethodReference;
                            if (called == null) continue;
                            Check(!(called.DeclaringType.FullName == "UnityEngine.Screen" && called.Name.StartsWith("SetResolution")), "Resolution mutation");
                            Check(!(called.DeclaringType.FullName == "UnityEngine.Application" && called.Name == "set_targetFrameRate"), "Frame limit mutation");
                            Check(called.DeclaringType.FullName != "UnityEngine.QualitySettings", "Global quality mutation");
                        }
            }
            Console.WriteLine("PASS: game signatures, native idle/pooling assumptions and mod API boundaries (" + checks + " checks)");
            return 0;
        }
        catch (Exception e) { Console.Error.WriteLine(e); return 1; }
    }
}
