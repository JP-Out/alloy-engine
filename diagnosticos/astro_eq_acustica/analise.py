"""Nível por oitava de cada fase marcada pela bancada, relativo à primeira fase (mediana dos quadros)."""
import sys, wave, numpy as np
rec, start_file, log = sys.argv[1:4]
start = int(open(start_file).read()) / 1000
with wave.open(rec) as w:
    rate = w.getframerate(); ch = w.getnchannels()
    x = np.frombuffer(w.readframes(w.getnframes()), "<i2").astype(float) / 32768
x = x.reshape(-1, ch)[:, 0]
marks = [(int(l.split()[1]) / 1000, " ".join(l.split()[2:])) for l in open(log) if l.startswith("MARCA ")]
bands = [63, 125, 250, 500, 1000, 2000, 4000]
def psd(seg, n=4096):
    win = np.hanning(n); hop = n // 2
    frames = [seg[i:i + n] * win for i in range(0, len(seg) - n, hop)]
    p = np.median([np.abs(np.fft.rfft(fr)) ** 2 for fr in frames], axis=0)
    return np.fft.rfftfreq(n, 1 / rate), p
rows = []
for (t, label), nxt in zip(marks, marks[1:]):
    a, b = int((t - start + 2.0) * rate), int((nxt[0] - start - 1.0) * rate)
    seg = x[a:b]
    f, p = psd(seg)
    lv = [10 * np.log10(np.sum(p[(f >= c / 2**0.5) & (f < c * 2**0.5)]) + 1e-20) for c in bands]
    total = 10 * np.log10(np.sum(p[(f >= 80) & (f < 7000)]) + 1e-20)
    rms = 20 * np.log10(np.sqrt(np.mean(seg ** 2)) + 1e-12)
    rows.append((label, rms, total, lv))
base = rows[0]
print(f"{'fase':26} {'RMS dBFS':>8} {'Δ total':>8} " + " ".join(f"{c:>6}" for c in bands))
for label, rms, total, lv in rows:
    print(f"{label:26} {rms:8.1f} {total - base[2]:8.1f} " + " ".join(f"{v - b:6.1f}" for v, b in zip(lv, base[3])))
