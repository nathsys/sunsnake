import { load } from './engine.js';
import { create } from './network.js';

const $ = (id) => document.getElementById(id);
const results = {
  stalemate: 'Draw by stalemate',
  fifty: 'Draw by the fifty-move rule',
  repetition: 'Draw by repetition',
  material: 'Draw, nobody can checkmate',
};

let text = '';
const rules = await load((piece) => (text += piece));
let worker;
let human = 'w';
let moves = [];
let names = [];
let chosen = null;
let thinking = false;
let best = null;
let coach = null;
let network = null;
let hint = null;
let state;

/** Board, legal moves and result after some moves. */
function read(list) {
  text = '';
  rules.position(list.join('\n'));
  const lines = Object.fromEntries(text.trim().split('\n').map((l) => [l.split(' ')[0], l.split(' ').slice(1)]));
  return { board: lines.board[0], check: lines.check[0] === 'true', legal: lines.moves, result: lines.result[0], turn: list.length % 2 ? 'b' : 'w' };
}

const index = (square) => (8 - square[1]) * 8 + 'abcdefgh'.indexOf(square[0]);

/** Short name of a move, such as Nxf7+. */
function name(before, move, after) {
  const [from, to] = [move.slice(0, 2), move.slice(2, 4)];
  const piece = before.board[index(from)].toUpperCase();
  const end = after.result === 'checkmate' ? '#' : after.check ? '+' : '';
  if (piece === 'K' && Math.abs(index(from) - index(to)) === 2) return (to[0] === 'g' ? 'O-O' : 'O-O-O') + end;
  const takes = before.board[index(to)] !== '.' || (piece === 'P' && from[0] !== to[0]) ? 'x' : '';
  if (piece === 'P') return (takes && from[0] + takes) + to + (move[4] ? '=' + move[4].toUpperCase() : '') + end;
  const twins = before.legal.filter((m) => m.slice(2, 4) === to && m.slice(0, 2) !== from && before.board[index(m)].toUpperCase() === piece);
  let origin = '';
  if (twins.length) origin = twins.every((m) => m[0] !== from[0]) ? from[0] : twins.every((m) => m[1] !== from[1]) ? from[1] : from;
  return piece + origin + takes + to + end;
}

function drawPiece(piece) {
  const color = piece === piece.toUpperCase() ? 'w' : 'b';
  return `<img src="pieces/${color}${piece.toUpperCase()}.svg" alt="" draggable="false">`;
}

/** Shows the network for this position, or for the end of a line the engine looks at. */
function look(line = [], title = 'The position on the board') {
  if (!$('network-on').checked) return;
  network ??= create((what, input) => {
    text = '';
    rules[what](input);
    return text.trim().split(' ').map(Number);
  });
  const list = [...moves, ...line];
  network(list, read(list).board, read(list.slice(0, -1)).board, title);
}

function draw() {
  const last = moves.at(-1);
  const targets = chosen ? state.legal.filter((m) => m.startsWith(chosen)).map((m) => m.slice(2, 4)) : [];
  $('board').replaceChildren(...Array.from({ length: 64 }, (_, i) => {
    const at = human === 'w' ? i : 63 - i;
    const square = 'abcdefgh'[at % 8] + (8 - Math.floor(at / 8));
    const piece = state.board[at];
    const cell = document.createElement('button');
    cell.className = 'square';
    cell.dataset.square = square;
    cell.ariaLabel = square;
    cell.classList.toggle('dark', (at + Math.floor(at / 8)) % 2 === 1);
    cell.classList.toggle('last', !!last && (last.startsWith(square) || last.slice(2, 4) === square));
    cell.classList.toggle('chosen', square === chosen);
    cell.classList.toggle('check', state.check && piece === (state.turn === 'w' ? 'K' : 'k'));
    cell.classList.toggle('target', targets.includes(square));
    cell.classList.toggle('taken', targets.includes(square) && piece !== '.');
    cell.innerHTML = (piece === '.' ? '' : drawPiece(piece))
      + (i % 8 === 0 ? `<span class="name rank">${square[1]}</span>` : '')
      + (i >= 56 ? `<span class="name file">${square[0]}</span>` : '');
    return cell;
  }));
  $('moves').innerHTML = names.reduce((html, n, i) => html + (i % 2 ? `<b>${n}</b></li>` : `<li><span>${i / 2 + 1}.</span><b>${n}</b>`), '');
  $('moves').scrollTop = $('moves').scrollHeight;
  $('score').className = human === 'w' ? '' : 'flipped';
  $('undo').disabled = moves.length < (human === 'w' ? 1 : 2);
  const win = state.turn === human ? 'Checkmate, Sunsnake wins' : 'Checkmate, you win!';
  $('status').textContent = state.result === 'checkmate' ? win : results[state.result] ?? (thinking ? 'Sunsnake is thinking' : 'Your move');
  if (hint) showHint();
}

/** Shows the best move for the player. */
function showHint() {
  drawArrow(hint, 'hint');
  $('status').textContent = `Your move, best is ${name(state, hint, read([...moves, hint]))}`;
}

/** Looks for the best move for the player, in its own worker so the game doesn't wait for it. */
function advise() {
  if (coach) coach.onmessage = null;
  coach?.terminate();
  coach = hint = null;
  if (thinking || state.result !== 'none' || !$('advice').checked) return;
  coach = new Worker('worker.js', { type: 'module' });
  coach.onmessage = ({ data }) => {
    const move = data.match(/^info .* pv (\w+)/)?.[1];
    if (!move) return;
    hint = move;
    showHint();
  };
  coach.postMessage({ moves, go: 'movetime 1000' });
}

function play(move) {
  const after = read([...moves, move]);
  names.push(name(state, move, after));
  moves.push(move);
  state = after;
  chosen = null;
  next();
}

/** Lets the engine move when it is its turn. */
function next() {
  thinking = state.result === 'none' && state.turn !== human;
  if (thinking) worker.postMessage({ moves, go: $('time').value });
  advise();
  look();
  history.replaceState(null, '', '#' + (human === 'b' ? 'black,' : '') + moves.join(','));
  draw();
}

/** Draws an arrow over the board for a move. */
function drawArrow(move, kind = '') {
  const [x, y, toX, toY] = [move.slice(0, 2), move.slice(2, 4)].flatMap((square) => {
    const at = human === 'w' ? index(square) : 63 - index(square);
    return [at % 8 + 0.5, Math.floor(at / 8) + 0.5];
  });
  const length = Math.hypot(toX - x, toY - y);
  const angle = Math.atan2(toY - y, toX - x) * 180 / Math.PI;
  const path = `M 0 -0.09 H ${length - 0.4} V -0.27 L ${length} 0 L ${length - 0.4} 0.27 V 0.09 H 0 Z`;
  $('arrow')?.remove();
  $('board').insertAdjacentHTML('beforeend', `<svg id="arrow" class="${kind}" viewBox="0 0 8 8"><path d="${path}" transform="translate(${x} ${y}) rotate(${angle})"/></svg>`);
}

/** Shows the moves the engine expects from here. */
function showLine(line) {
  let before = state;
  const words = line.map((move, i) => {
    const after = read([...moves, ...line.slice(0, i + 1)]);
    const ply = moves.length + i;
    const number = ply % 2 === 0 ? `${ply / 2 + 1}.\u00a0` : i === 0 ? `${(ply + 1) / 2}...\u00a0` : '';
    const word = number + name(before, move, after);
    before = after;
    return word;
  });
  $('line').textContent = words.join(' ');
  look(line, `Where the engine thinks this is going: ${words.join(' ')}`);
}

/** Shows a line of the search. */
function show(line) {
  const word = (key) => line.match(new RegExp(` ${key} (-?\\w+)`))?.[1];
  if (line.startsWith('bestmove') && thinking) return play(line.split(' ')[1]);
  if (line.startsWith('line') && thinking) return showLine([best, ...line.split(' ').slice(1)]);
  if (!line.startsWith('info') || !word('depth')) return;
  best = word('pv');
  drawArrow(best);
  const sign = state.turn === 'w' ? 1 : -1;
  const mate = word('mate');
  const score = mate ? Math.sign(mate) * sign * 100 : (word('cp') / 100) * sign;
  $('cp').textContent = mate ? `${mate * sign > 0 ? 'White' : 'Black'} mates in ${Math.abs(mate)}` : (score > 0 ? '+' : '') + score.toFixed(2);
  $('score').firstElementChild.style.height = `${100 / (1 + Math.exp(-score * 0.45))}%`;
  $('depth').textContent = word('depth');
  $('nodes').textContent = Number(word('nodes')).toLocaleString('en');
  $('nps').textContent = Number(word('nps')).toLocaleString('en');
}

/** Starts from some moves, with a new worker because the old one can be in the middle of a search. */
function start(color, list = []) {
  worker?.terminate();
  worker = new Worker('worker.js', { type: 'module' });
  worker.onmessage = ({ data }) => show(data);
  human = color;
  moves = [];
  names = [];
  chosen = null;
  state = read([]);
  for (const id of ['cp', 'depth', 'nodes', 'nps']) $(id).textContent = '-';
  $('score').firstElementChild.style.height = '50%';
  $('line').textContent = '';
  for (const move of list) {
    if (!state.legal.includes(move)) break;
    const after = read([...moves, move]);
    names.push(name(state, move, after));
    moves.push(move);
    state = after;
  }
  next();
}

/** Plays a move from one square to another, and asks for the piece when a pawn promotes. */
function tryMove(from, to) {
  const found = state.legal.filter((m) => m.startsWith(from + to));
  if (found.length <= 1) return found.length ? play(found[0]) : undefined;
  const box = document.createElement('div');
  box.id = 'choose';
  for (const piece of 'qrbn') {
    const button = document.createElement('button');
    button.innerHTML = drawPiece(human === 'w' ? piece.toUpperCase() : piece);
    button.onclick = () => play(from + to + piece);
    box.append(button);
  }
  $('board').append(box);
}

const squareAt = (event) => document.elementFromPoint(event.clientX, event.clientY)?.closest('.square')?.dataset.square;

$('board').onpointerdown = (event) => {
  const square = squareAt(event);
  if (!square || thinking || state.result !== 'none') return;
  if (chosen && state.legal.some((m) => m.startsWith(chosen + square))) return tryMove(chosen, square);
  chosen = state.legal.some((m) => m.startsWith(square)) ? square : null;
  draw();
};
$('board').onpointerup = (event) => {
  const square = squareAt(event);
  if (chosen && square && square !== chosen) tryMove(chosen, square);
};
$('thoughts').onchange = () => document.body.classList.toggle('quiet', !$('thoughts').checked);
$('network-on').onchange = () => {
  $('network').hidden = !$('network-on').checked;
  document.body.classList.toggle('inside', $('network-on').checked);
  look();
};
$('advice').onchange = () => {
  advise();
  draw();
};
$('new-white').onclick = () => start('w');
$('new-black').onclick = () => start('b');
$('undo').onclick = () => start(human, moves.slice(0, state.turn === human ? -2 : -1));

const link = location.hash.slice(1).split(',').filter(Boolean);
start(link[0] === 'black' ? 'b' : 'w', link.filter((m) => m !== 'black'));
