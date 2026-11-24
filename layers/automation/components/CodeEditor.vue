<script setup lang="ts">
import { javascript } from '@codemirror/lang-javascript'
import { oneDark } from '@codemirror/theme-one-dark'
import { basicSetup, EditorView } from 'codemirror'
import { onBeforeUnmount, onMounted, useTemplateRef, watch } from 'vue'

const props = defineProps<{ label: string }>()
const code = defineModel<string>({ required: true })
const host = useTemplateRef<HTMLElement>('host')
let view: EditorView | undefined

onMounted(() => {
  view = new EditorView({
    doc: code.value,
    parent: host.value!,
    extensions: [
      basicSetup,
      javascript(),
      oneDark,
      EditorView.lineWrapping,
      EditorView.contentAttributes.of({ 'aria-label': props.label }),
      EditorView.updateListener.of((u) => {
        if (u.docChanged) code.value = u.state.doc.toString()
      }),
    ],
  })
})
watch(code, (next) => {
  if (view && next !== view.state.doc.toString()) {
    view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: next } })
  }
})
onBeforeUnmount(() => view?.destroy())
</script>

<template>
  <div ref="host" class="editor" />
</template>

<style scoped>
.editor {
  min-height: 0;
  border: 1px solid var(--line);
  border-radius: var(--radius);
  overflow: hidden;
  user-select: text;
}
.editor :deep(.cm-editor) {
  height: 100%;
  background: var(--surface);
}
.editor :deep(.cm-gutters) {
  background: var(--panel);
}
.editor :deep(.cm-scroller) {
  font-family: var(--font-mono);
  font-size: 13px;
}
</style>
