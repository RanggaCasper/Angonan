/** Scripts that show the API. Texts are taken from the translations. */
export const EXAMPLES = [
  {
    key: 'basic',
    code: `// Posisi 0..1 dari kiri-atas layar, jadi cocok untuk semua ukuran HP.
key('home');
wait(1000);
swipe(0.5, 0.8, 0.5, 0.2, 400);   // geser ke atas
wait(800);
tap(0.5, 0.5);
log('selesai di', device.model);
`,
  },
  {
    key: 'app',
    code: `// Buka aplikasi, tunggu, lalu simpan screenshot.
launch('com.android.settings');
wait(2500);
const file = screenshot();
log('screenshot:', file);
key('back');
key('home');
`,
  },
  {
    key: 'typing',
    code: `// Ketuk kolom isian lebih dulu, lalu ketik. Emoji didukung.
tap(0.5, 0.12);
wait(700);
text('Halo dari ' + device.id + ' 🙂');
key('enter');
`,
  },
  {
    key: 'shell',
    code: `// Periksa baterai dan hentikan bila terlalu rendah.
const out = shell('dumpsys battery').output;
const level = Number(/level: (\\d+)/.exec(out)?.[1]);
log('baterai', level + '%');
if (level < 20) throw new Error('baterai terlalu rendah');
`,
  },
  {
    key: 'loop',
    code: `// Ulangi dengan variabel dan fungsi biasa.
function buka(x, y) {
  tap(x, y);
  wait(1500);
  key('back');
  wait(500);
}
for (let i = 0; i < 3; i++) {
  log('putaran', i + 1, 'dari skrip, loop ke', device.loop);
  buka(0.2 + i * 0.3, 0.4);
}
`,
  },
] as const

/** Shown next to the editor. */
export const REFERENCE = [
  ['tap(x, y, ms?)', 'tap'],
  ['swipe(x1, y1, x2, y2, ms?)', 'swipe'],
  ['text(teks)', 'text'],
  ["key('back' | 'home' | 'recent' | 'enter' | 'backspace' | 'volUp' | …)", 'key'],
  ["launch('com.example.app')", 'launch'],
  ['wait(ms)', 'wait'],
  ['screenshot()', 'screenshot'],
  ["shell('…') → { output, exitCode }", 'shell'],
  ['log(…)', 'log'],
  ['device.id, .model, .android, .api, .battery, .loop', 'device'],
] as const
