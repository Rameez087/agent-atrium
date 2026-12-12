"""Make the bundled mono IMA ADPCM loops from the recordings in CREDITS.md."""
from array import array
from pathlib import Path
import math
import struct
import subprocess
import sys
import tempfile

RATE = 22050
ALIGN = 256
FRAMES = 1 + (ALIGN - 4) * 2
TRACKS = {
    "fire": (1.0, 29, -25),
    "rain": (8.0, 40, -25),
    "wind": (9.0, 40, -26),
    "forest": (2.0, 32, -25),
    "water": (9.0, 40, -27),
    "fan": (10.0, 42, -29),
    "lofi": (9.0, 73, -25),
}


def riff_data(wav):
    if wav[:4] != b"RIFF" or wav[8:12] != b"WAVE":
        raise ValueError("Invalid WAV container")
    offset = 12
    while offset + 8 <= len(wav):
        name, size = struct.unpack_from("<4sI", wav, offset)
        offset += 8
        if name == b"data":
            return wav[offset:offset + size]
        offset += size + size % 2
    raise ValueError("Missing ADPCM audio")


def prepare(source, output, start, duration, rms_db):
    raw = subprocess.check_output([
        "ffmpeg", "-v", "error", "-ss", str(start), "-i", str(source),
        "-t", str(duration + 2), "-af",
        "highpass=f=45,lowpass=f=8300,acompressor=threshold=-11dB:ratio=3:attack=15:release=120",
        "-ac", "1", "-ar", str(RATE), "-f", "s16le", "pipe:1",
    ])
    samples = array("h")
    samples.frombytes(raw)
    if sys.byteorder != "little":
        samples.byteswap()
    seam = RATE * 2
    length = ((len(samples) - seam) // FRAMES) * FRAMES
    if length < 10 * RATE:
        raise ValueError(f"Recording is too short: {source}")
    samples = samples[:length + seam]
    for i in range(seam):
        blend = (1 - math.cos(math.pi * i / seam)) / 2
        samples[i] = round(samples[length + i] * (1 - blend) + samples[i] * blend)
    samples = samples[:length]
    rms = math.sqrt(sum(sample * sample for sample in samples) / length)
    gain = 32767 * 10 ** (rms_db / 20) / max(rms, 1)
    for i, sample in enumerate(samples):
        value = sample * gain
        # Keep occasional loud pops from setting the level for an entire recording.
        if abs(value) > 8000:
            value = math.copysign(8000 + 6500 * math.tanh((abs(value) - 8000) / 6500), value)
        samples[i] = round(value)
    if sys.byteorder != "little":
        samples.byteswap()
    with tempfile.TemporaryDirectory() as directory:
        wav = Path(directory) / "encoded.wav"
        subprocess.run([
            "ffmpeg", "-v", "error", "-f", "s16le", "-ar", str(RATE), "-ac", "1",
            "-i", "pipe:0", "-c:a", "adpcm_ima_wav", "-block_size", str(ALIGN), str(wav),
        ], input=samples.tobytes(), check=True)
        audio = riff_data(wav.read_bytes())
    if len(audio) != length // FRAMES * ALIGN:
        raise ValueError(f"Unexpected ADPCM block count in {source}")
    output.write_bytes(audio)
    print(f"{output.name}: {length / RATE:.1f} seconds, {len(audio):,} bytes")


if __name__ == "__main__":
    originals = Path(sys.argv[1])
    dest = Path(__file__).resolve().parent
    for key, parameters in TRACKS.items():
        prepare(originals / (key + ".mp3"), dest / (key + ".ima"), *parameters)
