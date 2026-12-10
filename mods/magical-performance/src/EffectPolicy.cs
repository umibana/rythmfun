using System;
using System.Text;

namespace RythmFun.Magical
{
    public enum Level { Original, Reduced, Off }
    public enum Family { Fireworks, Tap, Ex, Hold, HoldRelease, Break, Touch, Center }

    public sealed class Settings
    {
        public bool Enabled = true;
        public bool OptimizeIdle = true;
        public readonly Level[] Levels = new Level[8];

        public Level GetLevel(Family family) { return Enabled ? Levels[(int)family] : Level.Original; }

        public Settings Clone()
        {
            var copy = new Settings { Enabled = Enabled, OptimizeIdle = OptimizeIdle };
            Array.Copy(Levels, copy.Levels, Levels.Length);
            return copy;
        }

        public static Settings Parse(string text)
        {
            var result = new Settings();
            foreach (string raw in (text ?? "").TrimStart('\uFEFF').Split('\n'))
            {
                string line = raw.Trim();
                if (line.StartsWith("#") || line.StartsWith(";")) continue;
                int equals = line.IndexOf('=');
                if (equals < 1) continue;
                string key = line.Substring(0, equals).Trim();
                string value = line.Substring(equals + 1).Trim();
                bool boolean;
                if (key.Equals("Enabled", StringComparison.OrdinalIgnoreCase))
                { if (bool.TryParse(value, out boolean)) result.Enabled = boolean; continue; }
                if (key.Equals("OptimizeIdle", StringComparison.OrdinalIgnoreCase))
                { if (bool.TryParse(value, out boolean)) result.OptimizeIdle = boolean; continue; }
                for (int i = 0; i < result.Levels.Length; i++)
                    if (key.Equals(((Family)i).ToString(), StringComparison.OrdinalIgnoreCase))
                        foreach (Level level in Enum.GetValues(typeof(Level)))
                            if (value.Equals(level.ToString(), StringComparison.OrdinalIgnoreCase)) result.Levels[i] = level;
            }
            return result;
        }

        public string Serialize()
        {
            var text = new StringBuilder("# RythmFun Magical Performance — F8 abre el panel.\n# Original / Reduced / Off. Aplicar entre canciones.\n");
            text.Append("Enabled=").Append(Enabled.ToString().ToLowerInvariant()).Append('\n');
            text.Append("OptimizeIdle=").Append(OptimizeIdle.ToString().ToLowerInvariant()).Append('\n');
            for (int i = 0; i < Levels.Length; i++) text.Append((Family)i).Append('=').Append(Levels[i]).Append('\n');
            return text.ToString();
        }
    }

    public static class Policy
    {
        static readonly Family[] Slots = { Family.Touch, Family.Tap, Family.Hold, Family.HoldRelease, Family.Ex, Family.Break, Family.Center };
        public static Family FamilyForIndex(int index)
        {
            if (index < 0 || index >= Slots.Length) throw new ArgumentOutOfRangeException("index");
            return Slots[index];
        }
        public static int ParticleLimit(int original, Level level)
        {
            return level == Level.Reduced && original > 0 ? Math.Max(1, original / 2) : original;
        }
        public static bool ShouldRunIdleUpdate(bool enabled, bool optimize, bool tracked, bool rootActive)
        {
            return !enabled || !optimize || !tracked || rootActive;
        }
    }

    public sealed class ParticleBudget
    {
        readonly int capacity;
        readonly float timeRate, distanceRate;
        public ParticleBudget(int capacity, float timeRate, float distanceRate)
        { this.capacity = capacity; this.timeRate = timeRate; this.distanceRate = distanceRate; }
        public int Capacity(Level level) { return Policy.ParticleLimit(capacity, level); }
        public float TimeRate(Level level) { return timeRate * (level == Level.Reduced ? 0.5f : 1f); }
        public float DistanceRate(Level level) { return distanceRate * (level == Level.Reduced ? 0.5f : 1f); }
    }

    public sealed class SettingsSession
    {
        public Settings Active { get; private set; }
        public Settings Requested { get; private set; }
        public bool InSong { get; private set; }
        public bool Pending { get; private set; }
        public SettingsSession(Settings initial) { Active = initial.Clone(); Requested = initial.Clone(); }
        public void BeginSong() { InSong = true; }
        public void EndSong() { InSong = false; Active = Requested.Clone(); Pending = false; }
        public void Request(Settings settings)
        {
            Requested = settings.Clone();
            if (InSong) Pending = true;
            else { Active = Requested.Clone(); Pending = false; }
        }
    }
}
