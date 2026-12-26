import { load } from './engine.js';

// The engine prints in small pieces, the page gets whole lines.
let text = '';
const engine = load((piece) => {
  text += piece;
  const lines = text.split('\n');
  text = lines.pop();
  for (const line of lines) postMessage(line);
});

onmessage = async ({ data }) => (await engine).run(data);
