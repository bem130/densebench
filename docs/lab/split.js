// All rectangles are in the same logical coordinate system, including nested splits.
const DensebenchSplit = (() => {
  const clamp = (n, lo, hi) => Math.max(lo, Math.min(n, hi));
  const leaf = id => ({ id });
  const split = (axis, children, weights = children.map(() => 1)) => ({ axis, children, weights });

  function verify(root) {
    const ids = new Set();
    const visit = node => {
      if (!node.children) {
        if (!node.id || ids.has(node.id)) throw Error('Expected a unique panel ID');
        ids.add(node.id);
        return;
      }
      const { axis, children, weights } = node;
      if (!['x','y'].includes(axis) || children.length < 2 || weights.length !== children.length ||
          weights.some(n => !Number.isFinite(n) || n < 0) || !weights.some(n => n > 0))
        throw Error('Invalid split');
      children.forEach(visit);
    };
    visit(root);
    return ids;
  }

  // Reserve minima for constrained children, then redistribute the remaining length.
  function allocate(length, weights, mins) {
    let available = length;
    const out = mins.slice();
    let active = weights.map((_, i) => i);
    while (active.length) {
      const sum = active.reduce((s, i) => s + weights[i], 0);
      const share = i => available * (sum ? weights[i] / sum : 1 / active.length);
      const fixed = active.filter(i => share(i) < mins[i]);
      if (!fixed.length) {
        active.forEach(i => { out[i] = share(i); });
        break;
      }
      fixed.forEach(i => { available -= mins[i]; });
      active = active.filter(i => !fixed.includes(i));
    }
    return out;
  }

  function layout(root, box, { gap = 5, min = () => [36, 28], scale = 1 } = {}) {
    verify(root);
    if (!(scale > 0 && Number.isFinite(scale)) || !Number.isFinite(gap) || gap < 0 ||
        ![box.x,box.y,box.w,box.h].every(Number.isFinite) || box.w < 0 || box.h < 0)
      throw Error('Invalid bounds');
    const sizes = new Map(), panels = new Map(), bars = [];
    const measure = node => {
      let size;
      if (!node.children) {
        size = min(node.id);
        if (size.length !== 2 || !size.every(n => n >= 0 && Number.isFinite(n))) throw Error('Invalid minimum');
      } else {
        const parts = node.children.map(measure);
        size = ['x','y'].map((axis, k) => node.axis === axis
          ? parts.reduce((s, p) => s + p[k], gap * (parts.length - 1))
          : Math.max(...parts.map(p => p[k])));
      }
      sizes.set(node, size);
      return size;
    };
    const minimum = measure(root);
    const snap = v => Math.round(v * scale) / scale;
    function place(node, rect, path) {
      if (!node.children) return panels.set(node.id, rect);
      const { axis, weights, children } = node;
      const dim = axis === 'x' ? 'w' : 'h';
      const k = axis === 'x' ? 0 : 1;
      const length = rect[dim], count = children.length;
      // If the host cannot reflow, shrink separators and minima together.
      const factor = Math.min(1, length / (sizes.get(node)[k] || 1));
      const gutter = gap * factor;
      const mins = children.map(c => sizes.get(c)[k] * factor);
      const widths = allocate(Math.max(0, length - gutter * (count - 1)), weights, mins);
      const end = rect[axis] + length;
      let position = rect[axis], ideal = position;
      children.forEach((child, i) => {
        ideal += widths[i];
        const last = i === count - 1;
        const edge = last ? end : clamp(snap(ideal), position, end);
        place(child, { ...rect, [axis]: position, [dim]: edge - position }, [...path, i]);
        if (last) return;
        ideal += gutter;
        position = clamp(snap(ideal), edge, end);
        bars.push({ path, axis, i, widths, mins,
          rect: { ...rect, [axis]: edge, [dim]: position - edge } });
      });
    }
    place(root, box, []);
    return { panels, bars, minimum };
  }

  // Always measure the delta from pointer-down. Preserve all other siblings.
  function resize(root, bar, delta) {
    if (!Number.isFinite(delta)) throw Error('Invalid movement');
    const { path, widths, mins, i } = bar;
    const step = clamp(delta, mins[i] - widths[i], widths[i+1] - mins[i+1]);
    if (Math.abs(step) < 1e-8) return root;
    function update(node, depth) {
      if (depth === path.length) {
        // The shrinking child is above its minimum, so its length gives
        // the current length per weight unit even if siblings are clamped.
        const weights = node.weights.slice();
        const shrinking = step > 0 ? i+1 : i;
        const unit = widths[shrinking] / weights[shrinking];
        weights[i] = (widths[i] + step) / unit;
        weights[i+1] = (widths[i+1] - step) / unit;
        return { ...node, weights };
      }
      const children = node.children.slice(), j = path[depth];
      children[j] = update(children[j], depth + 1);
      return { ...node, children };
    }
    return update(root, 0);
  }

  function move(root, source, target, side) {
    const ids = verify(root);
    if (!ids.has(source) || !ids.has(target) || source === target) return root;
    if (!['left','right','top','bottom','center'].includes(side)) throw Error('Invalid drop');
    const tree = structuredClone(root);
    let from, to;
    function find(node) {
      if (node.children) node.children.forEach(find);
      else if (node.id === source) from = node;
      else if (node.id === target) to = node;
    }
    find(tree);
    function replace(node, a, b, reverse = false) {
      if (node === a) return b;
      if (reverse && node === b) return a;
      if (node.children) node.children = node.children.map(c => replace(c, a, b, reverse));
      return node;
    }
    if (side === 'center') return replace(tree, from, to, true);
    function detach(node) {
      if (!node.children) return node;
      const i = node.children.indexOf(from);
      if (i >= 0) {
        node.children.splice(i, 1);
        node.weights.splice(i, 1);
        if (!node.weights.some(Boolean)) node.weights.fill(1);
        if (node.children.length === 1) return node.children[0];
      } else node.children = node.children.map(detach);
      return node;
    }
    const rest = detach(tree);
    const axis = ['left','right'].includes(side) ? 'x' : 'y';
    const pair = ['left','top'].includes(side) ? [from,to] : [to,from];
    function insert(node) {
      if (node === to) return split(axis, pair);
      if (!node.children) return node;
      const i = node.children.indexOf(to);
      if (i >= 0 && node.axis === axis) {
        const half = node.weights[i] / 2;
        node.weights.splice(i, 1, half, half);
        node.children.splice(i, 1, ...pair);
      } else node.children = node.children.map(insert);
      return node;
    }
    return insert(rest);
  }

  return { leaf, split, layout, resize, move };
})();
if (typeof module !== 'undefined') module.exports = DensebenchSplit;
