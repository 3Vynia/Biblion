// The downloads of every kind, as the backend keeps them: they go on after a
// cut, and after closing Biblion.

import { api } from './api'
import { folders, isFolderService } from './folders.svelte'
import { confirm } from './dialog.svelte'
import { formatBytes } from './format'
import { tr, trn } from './i18n.svelte'
import type { DownloadItem, DownloadKind } from './types'

const keyOf = (d: { kind: DownloadKind; id: string }) => `${d.kind}:${d.id}`

/** On its way, now or as soon as it can. */
export const isMoving = (d: DownloadItem) => d.state === 'running' || d.state === 'queued' || d.state === 'waiting'

class Downloads {
  items = $state.raw<DownloadItem[]>([])
  /** Bytes per second of each one. */
  speed = $state<Record<string, number>>({})
  #seen = new Map<string, { done: number; at: number }>()
  #ended: ((d: DownloadItem) => void)[] = []
  #started = false

  readonly moving = $derived(this.items.filter(isMoving))
  /** 0 to 1, of what is on its way. */
  readonly fraction = $derived.by(() => {
    const total = this.moving.reduce((n, d) => n + d.total, 0)
    return total ? Math.min(1, this.moving.reduce((n, d) => n + d.done, 0) / total) : 0
  })

  start() {
    if (this.#started) return
    this.#started = true
    api.watchDownloads((items) => this.#set(items)).catch(() => (this.#started = false))
  }

  /** Called once for each one that ends well, whatever screen is open. */
  onDone(run: (d: DownloadItem) => void) {
    this.#ended.push(run)
  }

  #set(items: DownloadItem[]) {
    const before = new Map(this.items.map((d) => [keyOf(d), d.state]))
    this.items = items
    for (const d of items) {
      this.#measure(d)
      const was = before.get(keyOf(d))
      if (d.state === 'done' && was && was !== 'done') this.#ended.forEach((run) => run(d))
    }
  }

  #measure(d: DownloadItem) {
    const key = keyOf(d)
    const now = performance.now()
    const last = this.#seen.get(key)
    if (d.state !== 'running') {
      this.#seen.delete(key)
      delete this.speed[key]
    } else if (!last || d.done < last.done) this.#seen.set(key, { done: d.done, at: now })
    else if (now - last.at >= 1000) {
      const rate = ((d.done - last.done) * 1000) / (now - last.at)
      this.speed[key] = this.speed[key] === undefined ? rate : this.speed[key] * 0.7 + rate * 0.3
      this.#seen.set(key, { done: d.done, at: now })
    }
  }

  find(kind: DownloadKind, id: string): DownloadItem | undefined {
    return this.items.find((d) => d.kind === kind && d.id === id)
  }

  speedOf(d: DownloadItem): number {
    return this.speed[keyOf(d)] ?? 0
  }

  /** Asks where its service keeps things first, the first time. */
  async add(kind: DownloadKind, id: string, title: string, total: number) {
    if (isFolderService(kind) && !(await folders.ensure(kind))) return
    return api.addDownload(kind, id, title, total)
  }

  pause(d: DownloadItem) {
    void api.pauseDownload(d.kind, d.id)
  }

  resume(d: DownloadItem) {
    void api.resumeDownload(d.kind, d.id)
  }

  /** Cancelling deletes what came, so it asks first. */
  async remove(d: DownloadItem) {
    if (d.state !== 'done' && d.done > 0) {
      const ok = await confirm({
        title: tr('Cancel this download?'),
        message: tr('What came of “{title}” is deleted. To finish it another day, pause it instead.', { title: d.title }),
        confirmLabel: tr('Cancel the download'),
        danger: true,
      })
      if (!ok) return
    }
    await api.removeDownload(d.kind, d.id)
  }
}

export const downloads = new Downloads()

/** How much came: pages for manga chapters, bytes for the rest. */
export function amountOf(d: DownloadItem): string {
  if (d.kind === 'manga') return d.total ? tr('{done} of {total} pages', { done: d.done, total: d.total }) : tr('Getting the pages…')
  return d.total ? tr('{done} of {total}', { done: formatBytes(d.done), total: formatBytes(d.total) }) : formatBytes(d.done)
}

export function sizeOf(d: DownloadItem): string {
  if (d.kind === 'manga') return d.total ? trn(d.total, '{n} page', '{n} pages') : ''
  return d.total ? formatBytes(d.total) : ''
}
