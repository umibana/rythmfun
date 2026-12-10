using System;
using RythmFun.Magical;

public static class PolicyTests
{
    static int checks;
    static void Equal<T>(T expected, T actual, string message)
    {
        checks++;
        if (!object.Equals(expected, actual)) throw new Exception(message + ": expected " + expected + ", got " + actual);
    }
    public static int Main()
    {
        try
        {
            var original = Settings.Parse("");
            Equal(Level.Original, original.GetLevel(Family.Fireworks), "empty config preserves visuals");
            Equal(true, original.OptimizeIdle, "idle optimization default");
            var settings = Settings.Parse("Enabled=true\nFireworks=Off\nTap=Reduced\nEx=Off\nHold=Reduced\nHoldRelease=Off\nBreak=Reduced\nTouch=Off\nCenter=Reduced\nOptimizeIdle=false\n");
            Equal(Level.Off, settings.GetLevel(Family.Fireworks), "fireworks independent");
            Equal(Level.Reduced, settings.GetLevel(Family.Tap), "tap independent");
            Equal(Level.Off, settings.GetLevel(Family.Ex), "EX independent");
            Equal(Level.Reduced, settings.GetLevel(Family.Hold), "hold independent");
            Equal(Level.Off, settings.GetLevel(Family.HoldRelease), "release independent");
            Equal(Level.Reduced, settings.GetLevel(Family.Break), "break independent");
            Equal(Level.Off, settings.GetLevel(Family.Touch), "touch independent");
            Equal(Level.Reduced, settings.GetLevel(Family.Center), "center independent");
            Equal(false, settings.OptimizeIdle, "idle toggle");
            Equal(settings.Serialize(), Settings.Parse(settings.Serialize()).Serialize(), "config roundtrip");
            var copy = settings.Clone();
            copy.Levels[(int)Family.Fireworks] = Level.Original;
            Equal(Level.Off, settings.GetLevel(Family.Fireworks), "clone does not share levels");
            settings.Enabled = false;
            Equal(Level.Original, settings.GetLevel(Family.Fireworks), "master bypass restores original");
            settings.Enabled = true;
            Equal(Level.Off, settings.GetLevel(Family.Fireworks), "master retains choices");
            var invalid = Settings.Parse("Tap=potato\nBreak=999\nTouch=-1\nEnabled=nope\nOptimizeIdle=garbage\nUnknown=Off\n# Hold=Off\n; Ex=Off\n");
            Equal(Level.Original, invalid.GetLevel(Family.Tap), "invalid enum");
            Equal(Level.Original, invalid.GetLevel(Family.Break), "numeric enum rejected");
            Equal(Level.Original, invalid.GetLevel(Family.Touch), "negative enum rejected");
            Equal(true, invalid.Enabled, "invalid bool defaults");
            Equal(true, invalid.OptimizeIdle, "invalid idle bool defaults");
            Equal(Level.Original, invalid.GetLevel(Family.Hold), "comment ignored");
            Equal(Level.Original, invalid.GetLevel(Family.Ex), "semicolon comment ignored");
            Equal(Level.Off, Settings.Parse("\uFEFFTap = off\n").GetLevel(Family.Tap), "BOM and case");
            Equal(Family.Touch, Policy.FamilyForIndex(0), "touch slot");
            Equal(Family.Tap, Policy.FamilyForIndex(1), "tap slot");
            Equal(Family.Hold, Policy.FamilyForIndex(2), "hold slot");
            Equal(Family.HoldRelease, Policy.FamilyForIndex(3), "release slot");
            Equal(Family.Ex, Policy.FamilyForIndex(4), "EX slot");
            Equal(Family.Break, Policy.FamilyForIndex(5), "break slot");
            Equal(Family.Center, Policy.FamilyForIndex(6), "center slot");
            Equal(100, Policy.ParticleLimit(100, Level.Original), "original limit exact");
            Equal(50, Policy.ParticleLimit(100, Level.Reduced), "reduced limit");
            Equal(1, Policy.ParticleLimit(1, Level.Reduced), "keep one-particle cue");
            Equal(0, Policy.ParticleLimit(0, Level.Reduced), "original empty remains empty");
            Equal(true, Policy.ShouldRunIdleUpdate(false, true, true, false), "master bypass runs native");
            Equal(true, Policy.ShouldRunIdleUpdate(true, false, true, false), "optimization off runs native");
            Equal(true, Policy.ShouldRunIdleUpdate(true, true, false, false), "untracked controller runs native");
            Equal(true, Policy.ShouldRunIdleUpdate(true, true, true, true), "active root runs native");
            Equal(false, Policy.ShouldRunIdleUpdate(true, true, true, false), "inactive tracked root skips scan");
            var session = new SettingsSession(new Settings());
            session.BeginSong();
            session.Request(Settings.Parse("Tap=Off"));
            Equal(true, session.Pending, "change queued during song");
            Equal(Level.Original, session.Active.GetLevel(Family.Tap), "new objects during song keep active settings");
            session.EndSong();
            Equal(false, session.Pending, "queue applied after release");
            Equal(Level.Off, session.Active.GetLevel(Family.Tap), "release applies requested setting");
            session.Request(new Settings());
            Equal(Level.Original, session.Active.GetLevel(Family.Tap), "selection changes immediate");
            var budget = new ParticleBudget(101, 8f, 3f);
            Equal(50, budget.Capacity(Level.Reduced), "half capacity");
            Equal(4f, budget.TimeRate(Level.Reduced), "half time emission");
            Equal(1.5f, budget.DistanceRate(Level.Reduced), "half distance emission");
            Equal(101, budget.Capacity(Level.Original), "restore exact capacity");
            Equal(8f, budget.TimeRate(Level.Original), "restore exact rate");
            Equal(50, budget.Capacity(Level.Reduced), "repeated reduction uses original");
            Console.WriteLine("PASS: " + checks + " policy checks");
            return 0;
        }
        catch (Exception e) { Console.Error.WriteLine(e); return 1; }
    }
}
