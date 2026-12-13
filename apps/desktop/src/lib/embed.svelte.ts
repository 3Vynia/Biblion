// Writes the details of comics inside their files, for other programs to read.
// Always asked first; progress shows at the bottom of the window.

import { api, errorMessage } from './api'
import { confirm } from './dialog.svelte'
import { formatBytes } from './format'
import { tr, trn } from './i18n.svelte'
import { library } from './library.svelte'
import type { EmbedReport } from './types'

class Embedding {
  /** The file being written, from 0. */
  running = $state<{ done: number; total: number; stopping: boolean } | null>(null)
  result = $state<string | null>(null)
  failed = $state<string[]>([])

  async start(ids: number[]) {
    if (this.running) return
    this.dismiss()
    try {
      const plan = await api.embedPlan(ids)
      if (!plan.write && !plan.copy) {
        this.result = ids.length === 1 ? tr('This comic has its CBZ copy already. Open that copy to update it.') : tr('There is nothing to write: these comics have their CBZ copies already.')
        return
      }
      const parts = []
      if (plan.write) parts.push(trn(plan.write, 'The details are written inside {n} CBZ file. Its pages do not change.', 'The details are written inside {n} CBZ files. Their pages do not change.'))
      if (plan.copy)
        parts.push(
          trn(
            plan.copy,
            '{n} comic is in a format that cannot be written (such as CBR), so it is converted to CBZ, with the same pages and quality.',
            '{n} comics are in a format that cannot be written (such as CBR), so they are converted to CBZ, with the same pages and quality.',
          ),
        )
      const size = formatBytes(plan.copy_bytes)
      let replace = plan.copy > 0
      const ok = await confirm({
        title: plan.write ? tr('Write the details into the files?') : trn(plan.copy, 'Convert to CBZ?', 'Convert {n} comics to CBZ?'),
        message: parts.join('\n\n'),
        confirmLabel: plan.write ? tr('Write') : tr('Convert'),
        option: plan.copy
          ? {
              label: trn(plan.copy, 'Delete the original when it is done', 'Delete the originals when it is done'),
              hint: trn(
                plan.copy,
                'Only after checking every page of the new file. It does not go to the trash. Your place, notes and collections stay. Without this, both files stay and take {size} more.',
                'Each one only after checking every page of its new file. They do not go to the trash. Your place, notes and collections stay. Without this, all the files stay and take {size} more.',
                { size },
              ),
              checked: true,
              onchange: (v) => (replace = v),
            }
          : undefined,
      })
      if (!ok) return
      this.running = { done: 0, total: ids.length, stopping: false }
      const report = await api.embedDetails(ids, replace, (done) => this.running && (this.running.done = done))
      this.result = this.describe(report)
      this.failed = report.failed.map(([title, reason]) => `${title}: ${errorMessage(reason)}`)
      library.changed()
    } catch (e) {
      this.result = errorMessage(e)
    } finally {
      this.running = null
    }
  }

  describe(r: EmbedReport) {
    const parts = []
    if (r.written) parts.push(trn(r.written, 'Details written in {n} file.', 'Details written in {n} files.'))
    if (r.converted) parts.push(trn(r.converted, '{n} comic converted to CBZ, and its original deleted.', '{n} comics converted to CBZ, and their originals deleted.'))
    if (r.copied) parts.push(trn(r.copied, '{n} CBZ copy made.', '{n} CBZ copies made.'))
    if (r.failed.length) parts.push(trn(r.failed.length, '{n} file could not be written; it stays as it was.', '{n} files could not be written; they stay as they were.'))
    if (r.cancelled) parts.push(tr('Stopped. The files not reached stay as they were.'))
    return parts.join(' ')
  }

  stop() {
    if (!this.running) return
    this.running.stopping = true
    api.cancelEmbed().catch(() => {})
  }

  dismiss() {
    this.result = null
    this.failed = []
  }
}

export const embedding = new Embedding()
