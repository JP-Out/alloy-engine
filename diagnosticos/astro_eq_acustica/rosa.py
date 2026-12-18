"""Gera ruído rosa estéreo de 48 kHz a -20 dBFS RMS (REF-013/017, medição acústica do EQ do A50)."""
import sys, wave, numpy as np
path, secs = sys.argv[1], float(sys.argv[2])
rate = 48000; n = int(rate * secs)
rng = np.random.default_rng(13)
spec = np.fft.rfft(rng.standard_normal(n))
f = np.fft.rfftfreq(n, 1 / rate); f[0] = f[1]
x = np.fft.irfft(spec / np.sqrt(f), n)
x *= 10 ** (-20 / 20) / np.sqrt(np.mean(x ** 2))
fade = int(0.2 * rate); ramp = np.linspace(0, 1, fade)
x[:fade] *= ramp; x[-fade:] *= ramp[::-1]
pcm = (np.clip(x, -1, 1) * 32767).astype("<i2")
with wave.open(path, "wb") as w:
    w.setnchannels(2); w.setsampwidth(2); w.setframerate(rate)
    w.writeframes(np.repeat(pcm, 2).tobytes())
