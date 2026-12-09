<script>
  import { NodeResizer } from '@xyflow/svelte';
  import { renderNote } from '../markdown.js';

  /**
   * A text box on the canvas ("+ Text"; stored as a note): Markdown with math (layout.notes, ignored by the engine).
   * data: { text, onresize(id, {x, y, width, height}), onedit(id, text) }.
   * Double-click to edit in place; click outside or Ctrl+Enter to finish, Escape to cancel.
   */
  let { id, data, selected } = $props();
  let editing = $state(false);
  let draft = $state('');
  let area = $state();
  const html = $derived(renderNote(data.text));

  function start() {
    draft = data.text ?? '';
    editing = true;
    requestAnimationFrame(() => area?.focus());
  }
  function finish(keep = true) {
    if (!editing) return;
    editing = false;
    if (keep && draft !== data.text) data.onedit?.(id, draft);
  }
  function key(e) {
    e.stopPropagation(); // Backspace/Delete edit the text, not the canvas selection
    if (e.key === 'Escape') finish(false);
    else if (e.key === 'Enter' && (e.ctrlKey || e.metaKey)) finish(true);
  }
</script>

<NodeResizer minWidth={140} minHeight={60} isVisible={selected} color="#f6a03a" onResizeEnd={(_, p) => data.onresize?.(id, p)} />
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="note" class:selected class:editing ondblclick={() => !editing && start()}>
  {#if editing}
    <textarea
      bind:this={area}
      bind:value={draft}
      class="nodrag nowheel"
      aria-label="Text (Markdown)"
      spellcheck="true"
      onblur={() => finish(true)}
      onkeydown={key}
    ></textarea>
  {:else if data.text?.trim()}
    <div class="md nowheel" aria-label="Text box">{@html html}</div>
  {:else}
    <p class="empty">Empty text box. Double-click to write (Markdown, $math$).</p>
  {/if}
</div>

<style>
  .note {
    width: 100%;
    height: 100%;
    box-sizing: border-box;
    border: 1px solid #3a4462;
    border-left: 3px solid #6cb6ff;
    border-radius: 8px;
    background: #161b28;
    color: #d5dbe8;
    overflow: hidden;
  }
  .note.selected {
    border-color: #f6a03a;
  }
  .md {
    height: 100%;
    box-sizing: border-box;
    padding: 8px 14px;
    overflow: auto;
    font-size: 15px;
    line-height: 1.45;
    user-select: text;
    cursor: default;
  }
  .md :global(h1),
  .md :global(h2),
  .md :global(h3) {
    margin: 0.4em 0 0.3em;
    line-height: 1.25;
    color: #fff;
  }
  .md :global(h1) { font-size: 24px; }
  .md :global(h2) { font-size: 19px; }
  .md :global(h3) { font-size: 16px; }
  .md :global(p),
  .md :global(ul),
  .md :global(ol) { margin: 0.35em 0; }
  .md :global(ul),
  .md :global(ol) { padding-left: 1.3em; }
  .md :global(a) { color: #6cb6ff; }
  .md :global(code) {
    background: #0f1320;
    padding: 0 3px;
    border-radius: 3px;
    font-size: 12px;
  }
  .md :global(table) {
    border-collapse: collapse;
    margin: 0.4em 0;
    font-size: 14px;
  }
  .md :global(th),
  .md :global(td) {
    border: 1px solid #3a4462;
    padding: 2px 7px;
    text-align: left;
  }
  .md :global(img) { max-width: 100%; }
  .md :global(blockquote) {
    margin: 0.4em 0;
    padding-left: 10px;
    border-left: 2px solid #4a5370;
    color: #aab3c5;
  }
  textarea {
    width: 100%;
    height: 100%;
    box-sizing: border-box;
    resize: none;
    border: 0;
    padding: 8px 12px;
    background: #0f1320;
    color: #e6ebf5;
    font: 12px/1.45 ui-monospace, SFMono-Regular, Menlo, monospace;
  }
  .empty {
    margin: 10px 14px;
    color: #8a93a8;
    font-size: 12px;
  }
</style>
