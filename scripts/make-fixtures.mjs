// Generate small, self-contained WAV fixtures for manual playback checks.
import fs from "node:fs";
import path from "node:path";

const out = path.resolve("lilt/fixtures/music");
fs.mkdirSync(out, { recursive: true });
const sampleRate = 44100;
const tracks = [
  { file: "01 夜曲 - 周杰伦.wav", freq: 440, seconds: 4 },
  { file: "02 晴天 - 周杰伦.wav", freq: 523.25, seconds: 3 },
  { file: "03 海阔天空 - Beyond.wav", freq: 329.63, seconds: 5 },
];
for (const track of tracks) {
  const frames = Math.floor(sampleRate * track.seconds);
  const bytes = 44 + frames * 4;
  const buffer = Buffer.alloc(bytes);
  buffer.write("RIFF", 0);
  buffer.writeUInt32LE(bytes - 8, 4);
  buffer.write("WAVEfmt ", 8);
  buffer.writeUInt32LE(16, 16);
  buffer.writeUInt16LE(1, 20);
  buffer.writeUInt16LE(2, 22);
  buffer.writeUInt32LE(sampleRate, 24);
  buffer.writeUInt32LE(sampleRate * 4, 28);
  buffer.writeUInt16LE(4, 32);
  buffer.writeUInt16LE(16, 34);
  buffer.write("data", 36);
  buffer.writeUInt32LE(frames * 4, 40);
  for (let i = 0; i < frames; i++) {
    const fade = Math.min(1, i / 800, (frames - i) / 800);
    const value = Math.round(Math.sin(2 * Math.PI * track.freq * i / sampleRate) * 0.18 * 32767 * fade);
    buffer.writeInt16LE(value, 44 + i * 4);
    buffer.writeInt16LE(value, 44 + i * 4 + 2);
  }
  fs.writeFileSync(path.join(out, track.file), buffer);
  console.log(track.file, bytes);
}
