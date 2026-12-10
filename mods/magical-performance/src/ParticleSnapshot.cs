using UnityEngine;

namespace RythmFun.Magical
{
    // Capture once per instantiated decorative particle system, never per hit.
    internal sealed class ParticleSnapshot
    {
        readonly ParticleSystem particle;
        readonly ParticleBudget budget;
        readonly ParticleSystem.Burst[] bursts;
        readonly ParticleSystem.Burst[] reducedBursts;

        public ParticleSnapshot(ParticleSystem particle)
        {
            this.particle = particle;
            var emission = particle.emission;
            budget = new ParticleBudget(particle.main.maxParticles, emission.rateOverTimeMultiplier, emission.rateOverDistanceMultiplier);
            bursts = new ParticleSystem.Burst[emission.burstCount];
            emission.GetBursts(bursts);
            reducedBursts = (ParticleSystem.Burst[])bursts.Clone();
            for (int i = 0; i < reducedBursts.Length; i++)
            {
                var burst = reducedBursts[i];
                var count = burst.count;
                // Curve multiplier does not scale Constant / TwoConstants in Unity 2018.
                if (count.mode == ParticleSystemCurveMode.Constant) count.constant *= 0.5f;
                else if (count.mode == ParticleSystemCurveMode.TwoConstants)
                { count.constantMin *= 0.5f; count.constantMax *= 0.5f; }
                else count.curveMultiplier *= 0.5f;
                burst.count = count;
                reducedBursts[i] = burst;
            }
        }

        public void Apply(Level level)
        {
            if (particle == null) return;
            // Off is enforced at Play, with stop+clear; preserve settings for native pooling.
            var main = particle.main;
            main.maxParticles = budget.Capacity(level);
            var emission = particle.emission;
            emission.rateOverTimeMultiplier = budget.TimeRate(level);
            emission.rateOverDistanceMultiplier = budget.DistanceRate(level);
            emission.SetBursts(level == Level.Reduced ? reducedBursts : bursts);
        }

        public void StopAndClear()
        {
            if (particle != null) particle.Stop(false, ParticleSystemStopBehavior.StopEmittingAndClear);
        }
    }
}
