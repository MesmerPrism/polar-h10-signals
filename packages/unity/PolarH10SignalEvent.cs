using System;

namespace MesmerPrism.PolarH10Signals
{
    [Serializable]
    public sealed class PolarH10SignalEvent
    {
        public string stream;
        public long sensorTimestampNs;
        public long receiveUnixNs;
        public int bpm;
        public float[] rrIntervalsMs;
        public int[] samplesMicrovolts;
        public PolarH10AccSample[] samplesMg;

        public static PolarH10SignalEvent HeartRateRr(int bpm, float[] rrIntervalsMs, long receiveUnixNs)
        {
            return new PolarH10SignalEvent
            {
                stream = "bio:polar_hr_rr",
                bpm = bpm,
                rrIntervalsMs = rrIntervalsMs ?? Array.Empty<float>(),
                receiveUnixNs = receiveUnixNs
            };
        }

        public static PolarH10SignalEvent Ecg(long sensorTimestampNs, int[] samplesMicrovolts, long receiveUnixNs)
        {
            return new PolarH10SignalEvent
            {
                stream = "bio:polar_ecg",
                sensorTimestampNs = sensorTimestampNs,
                samplesMicrovolts = samplesMicrovolts ?? Array.Empty<int>(),
                receiveUnixNs = receiveUnixNs
            };
        }

        public static PolarH10SignalEvent Acc(long sensorTimestampNs, PolarH10AccSample[] samplesMg, long receiveUnixNs)
        {
            return new PolarH10SignalEvent
            {
                stream = "bio:polar_acc",
                sensorTimestampNs = sensorTimestampNs,
                samplesMg = samplesMg ?? Array.Empty<PolarH10AccSample>(),
                receiveUnixNs = receiveUnixNs
            };
        }
    }

    [Serializable]
    public struct PolarH10AccSample
    {
        public int xMg;
        public int yMg;
        public int zMg;

        public PolarH10AccSample(int xMg, int yMg, int zMg)
        {
            this.xMg = xMg;
            this.yMg = yMg;
            this.zMg = zMg;
        }
    }
}
