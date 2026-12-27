import { load } from './engine.js';

// The engine prints in small pieces, the page gets whole lines.
let text = '';
let engine;
let moves;
const loaded = load((piece) => {
  text += piece;
  const lines = text.split('\n');
  text = lines.pop();
  for (const line of lines) {
    postMessage(line);
    const best = line.match(/^info .* pv (\w+)/)?.[1];
    if (best) engine.line([...moves, best].join('\n'));
  }
});

onmessage = async ({ data }) => {
  engine = await loaded;
  moves = data.moves;
  engine.run(`position startpos moves ${moves.join(' ')}\ngo ${data.go}\n`);
};
