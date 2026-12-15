"""Original 120 BPM score and contact sounds for the 25 second Workshop cut."""
import wave
import numpy as np

rate = 48000
rng = np.random.default_rng(448)
out = np.zeros((rate * 25, 2))
tau = np.pi * 2


def time(seconds):
    return np.arange(round(rate * seconds)) / rate


def put(start, voice, pan=0, send=0):
    i = round(start * rate)
    n = min(len(voice), len(out) - i)
    if n <= 0:
        return
    pair = np.sqrt([1 - pan, 1 + pan])
    out[i:i+n] += voice[:n, None] * pair
    if send:
        for k in range(1, 4):
            put(start + k * .375, voice * send ** k, (-1)**k * .52)


def noise(t, lo, hi):
    f = np.fft.rfftfreq(len(t), 1/rate)
    band = np.exp(-(f / hi)**2) * (1 - np.exp(-(f / lo)**2))
    x = np.fft.irfft(np.fft.rfft(rng.normal(size=len(t))) * band, n=len(t))
    return x / np.std(x)


def key(start, note, amp, pan=0, decay=.16, bass=False):
    t = time(decay * 7)
    phase = tau * (440 * 2**((note - 69)/12)) * t
    tone = np.sin(phase + .56*np.sin(2*phase)*np.exp(-t/.035))
    tone += .24*np.sin(2.005*phase) + .09*np.sin(3.01*phase)
    env = np.exp(-t/decay) * (1-np.exp(-t/.004))
    put(start, amp*tone*env, pan, 0 if bass else .23)


# Twelve bars, then a two-beat tail. Soft syncopation leaves the impacts audible.
for bar in range(12):
    a = bar * 2
    root, chord = [(38,[65,69,72,76]),(34,[62,65,69,72]),(41,[65,69,72,79]),(36,[64,67,72,74])][bar%4]
    for j, note in enumerate(chord):
        key(a+.015*j, note-12, .046, (j-1.5)/3, .59)
    for beat, shift in [(0,0),(.75,12),(1.285,7),(1.75,12)]:
        if bar in (0,4,8,11) and beat>.7:
            continue
        key(a+beat, root+shift, .15 if not shift else .092, 0, .235 if not shift else .11, True)
    for b in [0,1,1.74] if bar%4==2 else [0,1]:
        t = time(.33)
        put(a+b,.36*np.sin(tau*(51*t+2.5*(1-np.exp(-t*52))))*np.exp(-t*17))
    for b in [.5,1.5]:
        t = time(.2)
        put(a+b,.066*(noise(t,1500,7000)+np.sin(1180*t))*np.exp(-t*29), .09)
    if bar not in (0,8,11):
        for j in range(8):
            t = time(.1)
            put(a+.25*j+.009*(j%2),(.023 if j%2 else .009)*noise(t,6500,12000)*np.exp(-50*t),.24*(-1)**j)
    motif = [(0,1),(.375,2),(.76,3),(1.25,1)] if bar%2==0 else [(.25,2),(.875,0),(1.5,1)]
    for b,k in motif:
        if bar in (3,6,10) and b<.7:
            continue
        key(a+b, chord[k] + (12 if bar in (4,5) else 0), .069, .31*np.cos(b*5), .13)

# Short pitched drops and filtered splashes timed to the filmed collisions.
def spray(at, duration, volume, high, pan=0):
    t = time(duration)
    for side in [-.28,.28]:
        env = np.sin(np.pi*t/duration)**.6 * np.exp(-1.65*t/duration)
        put(at, volume*noise(t,high*.055,high)*env, pan+side)


def drop(at, pitch, level, pan):
    t = time(.22)
    put(at, level*np.sin(tau*pitch*(t+3*t*t))*np.exp(-31*t), pan, .15)


for cue in [.57, 4.09, 9.32, 16.95, 19.46, 22.69]:
    spray(cue-.17, 1.23, .041, 3200)
    for j in range(16):
        drop(cue+rng.uniform(0,.64),rng.uniform(270,1080),rng.uniform(.007,.031),rng.uniform(-.7,.7))
spray(3.65,1.86,.026,6300,.35)
spray(5.63,1.84,.036,7400)
spray(14.35,2.07,.032,4800)
spray(20.3,1.6,.028,2500)
for j,b in enumerate([3.31,11.36,12.28,13.08]):
    drop(b,242,.12,-.33+.18*j)
for b in [6.0,6.45,11.94,12.95,13.78,17.53]:
    key(b,43,.143,0,.076,True)
for i,n in enumerate([38,57,65,69,76]):
    key(24+i*.031,n,.095,0,.32)
out[-rate//3:] *= np.linspace(1,0,rate//3)[:,None]
out = np.tanh(1.6*out)
with wave.open('target/reel/mix.wav','wb') as audio:
    audio.setparams((2,2,rate,0,'NONE',''))
    audio.writeframes((out * 28500).astype('<i2').tobytes())
