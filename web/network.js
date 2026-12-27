// Draws the network: a dot for every neuron, and what the chosen neuron looks at.
const HIDDEN = 256;
const SIDE = 16;
const STEP = 400 / 64;
const PIECES = 'KQRBNP';
const ORDER = 'PNBRQK';

const $ = (id) => document.getElementById(id);
const svg = (tag, attributes) => {
  const element = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  return element;
};
const signed = (value) => (value > 0 ? '+' : '') + value;
/** Piece of an input, in capitals for White. */
const letter = (i) => (i < 384 ? ORDER : ORDER.toLowerCase())[(i >> 6) % 6];
const pawns = (cp) => (cp > 0 ? '+' : '') + (cp / 100).toFixed(2);
/** From gray to blue for White or red for Black, with small values drawn stronger than they are. */
const color = (value) => `color-mix(in oklab, var(--${value > 0 ? 'white' : 'black'}-wins) ${Math.round(100 * Math.min(1, Math.abs(value)) ** 0.6)}%, var(--nobody))`;

/** Sets up the drawing, where ask(name, input) returns the numbers the engine prints. */
export function create(ask) {
  const printed = ask('outputs');
  const onMove = printed.pop();
  // The engine rounds scores to centipawns, but a weight is a whole number of steps.
  const outputs = printed.map((cp) => Math.round(cp / STEP) * STEP);
  // Neurons that like their own side come first, which gives both squares a top and a bottom.
  const order = Array.from({ length: HIDDEN }, (_, i) => i).sort((a, b) => outputs[b] - outputs[b + HIDDEN] - outputs[a] + outputs[a + HIDDEN]);
  const dots = [];
  const squares = [];
  let position;
  let chosen;

  for (const side of [0, 1]) {
    const grid = $(side ? 'black-view' : 'white-view');
    order.forEach((neuron, place) => {
      const id = side * HIDDEN + neuron;
      dots[id] = svg('circle', { cx: place % SIDE + 0.5, cy: Math.floor(place / SIDE) + 0.5, r: 0.06 });
      dots[id].dataset.neuron = id;
      grid.append(dots[id]);
    });
    grid.onpointermove = grid.onpointerdown = ({ target }) => target.dataset.neuron && choose(Number(target.dataset.neuron));
  }
  for (const row of [0, 1]) {
    for (const piece of PIECES) {
      const box = document.createElement('div');
      const board = svg('svg', { viewBox: '0 0 8 8' });
      for (let i = 0; i < 64; i++) board.append(svg('rect', { x: i % 8, y: i >> 3, width: 1, height: 1 }));
      box.innerHTML = `<img src="pieces/${'wb'[row]}${piece}.svg" alt="">`;
      box.append(board);
      $('looks').append(box);
      const first = 384 * row + 64 * ORDER.indexOf(piece);
      [...board.children].forEach((square, i) => (squares[first + i] = square));
    }
  }

  /** Score a neuron gives at full activity, seen from White. */
  const weight = (id) => {
    const side = id < HIDDEN ? 0 : 1;
    return outputs[id % HIDDEN + (side === position.turn ? 0 : HIDDEN)] * (position.turn ? -1 : 1);
  };
  const push = (id) => weight(id) * (position.values[id] / 255) ** 2;

  /** Shows how the chosen neuron gets to its vote. */
  function describe() {
    const added = ask('inputs', chosen);
    const start = added.pop();
    const direction = Math.sign(weight(chosen));
    const most = Math.max(...added.map(Math.abs));
    added.forEach((value, i) => {
      squares[i].style.fill = color(direction * value / most);
      squares[i].classList.toggle('here', position.board[i % 64] === letter(i));
    });
    const on = added.map((value, i) => ({ value, i })).filter(({ i }) => position.board[i % 64] === letter(i));
    const total = on.reduce((sum, { value }) => sum + value, start);
    const biggest = on.sort((a, b) => Math.abs(b.value) - Math.abs(a.value)).slice(0, 6);
    $('terms').innerHTML = biggest.map(({ value, i }) => {
      const width = 100 * Math.abs(value) / Math.max(1, Math.abs(biggest[0].value));
      const square = 'abcdefgh'[i % 8] + (8 - (i % 64 >> 3));
      return `<img src="pieces/${i < 384 ? 'w' : 'b'}${letter(i).toUpperCase()}.svg" alt=""><span>${square}</span><i class="${direction * value > 0 ? 'for-white' : 'for-black'}" style="width: ${width}%"></i><b>${signed(value)}</b>`;
    }).join('');
    const active = Math.max(0, Math.min(255, total)) / 255;
    $('neuron').textContent = `Up close: neuron ${chosen % HIDDEN + 1} of 256, seen from ${chosen < HIDDEN ? 'White' : 'Black'}`;
    $('start').textContent = start;
    $('total').textContent = total;
    $('active').textContent = `${Math.round(100 * active)}%`;
    $('weight').textContent = pawns(weight(chosen));
    $('vote').textContent = pawns(push(chosen));
  }

  function choose(id) {
    if (id === chosen) return;
    dots[chosen]?.classList.remove('chosen');
    chosen = id;
    dots[id].classList.add('chosen');
    describe();
  }

  /** Shows the network after some moves. */
  return function show(moves, board, before, title) {
    const values = ask('neurons', moves.join('\n'));
    const turn = moves.length % 2;
    const score = values.pop() * (turn ? -1 : 1);
    position = { values, turn, board };
    const pushes = values.map((_, id) => push(id));
    pushes.forEach((value, id) => {
      dots[id].style.r = `${0.07 + 0.39 * Math.sqrt(values[id] / 255)}px`;
      dots[id].style.fill = color(value / 80);
    });
    const sum = (sign) => pushes.reduce((total, value) => total + Math.max(0, sign * value), 0);
    $('seen').textContent = title;
    $('inputs-on').textContent = [...board].filter((piece) => piece !== '.').length;
    $('inputs-changed').textContent = [...board].reduce((n, piece, i) => n + (piece !== before[i]) * ((piece !== '.') + (before[i] !== '.')), 0);
    $('blue').textContent = pawns(sum(1));
    $('red').textContent = pawns(-sum(-1));
    $('on-move').textContent = pawns(turn ? -onMove : onMove);
    $('impression').textContent = pawns(score);
    if (chosen === undefined) choose(pushes.reduce((most, value, id) => (Math.abs(value) > Math.abs(pushes[most]) ? id : most), 0));
    else describe();
  };
}
