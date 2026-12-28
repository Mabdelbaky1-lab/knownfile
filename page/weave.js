// The woven pattern: the first 32 signs of a fingerprint (128 bits) as two motifs that repeat.
// Each motif is 8 x 8 cells, mirrored to the right and downwards. A cell is on where the bit is 1.

/** Rectangles of the pattern in cells: [x, y, width, inner]. `reps` motifs stand side by side, each 16 x 16. */
function patternCells(hash, reps = 8) {
  const bits = [...hash.slice(0, 32)].map(c => parseInt(c, 16).toString(2).padStart(4, '0')).join('');
  const out = [];
  for (let m = 0; m < reps; m++) {
    const motif = bits.slice((m % 2) * 64, (m % 2) * 64 + 64);
    for (let y = 0; y < 16; y++) {
      const r = y < 8 ? y : 15 - y;
      let from = 0, kind = -1;
      for (let x = 0; x <= 16; x++) {
        const c = x < 8 ? x : 15 - x;
        const k = x < 16 && motif[r * 8 + c] === '1' ? ((7 - r) + (7 - c) < 6 ? 1 : 0) : -1;
        if (k === kind) continue;
        if (kind >= 0) out.push([m * 16 + from, y, x - from, kind]);
        from = x; kind = k;
      }
    }
  }
  return out;
}

function weave(hash, reps = 8) {
  const NS = 'http://www.w3.org/2000/svg', d = ['', ''];
  for (const [x, y, w, inner] of patternCells(hash, reps)) d[inner] += `M${x} ${y}h${w}v1h${-w}z`;
  const s = document.createElementNS(NS, 'svg');
  s.setAttribute('viewBox', `0 0 ${reps * 16} 16`); s.setAttribute('aria-hidden', 'true'); s.setAttribute('focusable', 'false');
  d.forEach((p, i) => { const q = document.createElementNS(NS, 'path'); q.setAttribute('d', p); q.setAttribute('class', i ? 'in' : 'out'); s.append(q) });
  return s;
}
