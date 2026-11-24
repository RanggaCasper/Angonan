export const DEVICE_DRAG_TYPE = 'application/x-angonan-devices'

export function writeDraggedDevices(event: DragEvent, ids: string[]): void {
  event.dataTransfer?.setData(DEVICE_DRAG_TYPE, JSON.stringify(ids))
  if (event.dataTransfer) event.dataTransfer.effectAllowed = 'copy'
}

/** Device ids of a drop, or null when something else was dropped. */
export function readDraggedDevices(event: DragEvent): string[] | null {
  const raw = event.dataTransfer?.getData(DEVICE_DRAG_TYPE)
  if (!raw) return null
  try {
    const ids: unknown = JSON.parse(raw)
    return Array.isArray(ids) ? ids.filter((i) => typeof i === 'string') : null
  } catch {
    return null
  }
}
