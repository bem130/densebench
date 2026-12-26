// Reapply mdBook's theme (including syntax highlighting) on return from the lab.
function restoreBookTheme() {
  let theme;
  try { theme = localStorage.getItem('mdbook-theme'); } catch { return; }
  const choice = document.getElementById('mdbook-theme-' + (theme || 'default_theme'));
  if (choice?.classList.contains('theme') &&
      !document.documentElement.classList.contains(theme || 'navy')) choice.click();
}
window.addEventListener('pageshow', e => { if (e.persisted) restoreBookTheme(); });
window.addEventListener('storage', e => {
  if (e.key === 'mdbook-theme' || e.key === null) restoreBookTheme();
});

// Keep the desktop preference when the contents panel becomes an overlay.
(() => {
  const wide = matchMedia('(min-width: 1080px)');
  const toggle = document.getElementById('mdbook-sidebar-toggle-anchor');
  if (!toggle) return;
  let desktop = wide.matches ? toggle.checked : true;
  try {
    if (!wide.matches) desktop = localStorage.getItem('mdbook-sidebar') !== 'hidden';
  } catch {}
  wide.onchange = () => {
    if (!wide.matches) desktop = toggle.checked;
    if (toggle.checked !== (wide.matches && desktop))
      document.getElementById('mdbook-sidebar-toggle').click();
    try { localStorage.setItem('mdbook-sidebar', desktop ? 'visible' : 'hidden'); } catch {}
  };
})();

// Let controls handle events first, then keep them out of mdBook's shortcuts.
for (const scope of document.querySelectorAll('[data-playground]')) {
  const note = document.createElement('div');
  note.className = 'db-scope-note';
  note.tabIndex = scope.tabIndex = -1;
  note.textContent = '操作見本';
  scope.before(note);
  const inside = () => scope.contains(document.activeElement);
  scope.addEventListener('focusin', () => {
    note.textContent = '見本を操作中　Esc で取消・本文へ';
  });
  scope.addEventListener('focusout', e => {
    if (!scope.contains(e.relatedTarget)) note.textContent = '操作見本';
  });
  scope.addEventListener('keydown', e => {
    e.stopPropagation();
    if (e.key !== 'Escape' || e.defaultPrevented || e.isComposing || e.repeat) return;
    e.preventDefault();
    note.focus({ preventScroll: true });
  });
  for (const type of ['keyup', 'keypress', 'beforeinput', 'input', 'change']) {
    scope.addEventListener(type, e => e.stopPropagation());
  }
  scope.addEventListener('pointerdown', e => {
    if (e.isPrimary && e.button === 0 && !e.target.closest('input, select, button, label, [tabindex="0"]')) {
      scope.focus({ preventScroll: true });
    }
    e.stopPropagation();
  });
  for (const type of ['pointermove', 'pointerup', 'pointercancel', 'mousedown', 'mousemove',
                      'mouseup', 'click', 'dblclick', 'contextmenu', 'wheel',
                      'touchstart', 'touchmove', 'touchend', 'touchcancel']) {
    scope.addEventListener(type, e => {
      if (inside() || type.startsWith('touch') || type === 'mousedown') e.stopPropagation();
    }, { passive: true });
  }
}
