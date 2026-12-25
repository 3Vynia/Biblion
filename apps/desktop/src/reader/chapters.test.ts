import { describe, expect, it } from 'vitest'
import { drawn } from './chapters.svelte'
import type { Book, BookSummary } from '../lib/types'

const book = (path: string, tags: string[] = []) => ({ path, format: 'pdf', metadata: { tags } }) as unknown as Book
const volume = (format: string) => ({ format }) as BookSummary

describe('which PDFs go on to the next chapter', () => {
  it('manga, manhwa and comics do', () => {
    expect(drawn(book('/books/Solo Leveling 01.pdf', ['Manhwa']))).toBe(true)
    expect(drawn(book('/home/ana/Manga/Berserk/Berserk 01.pdf'))).toBe(true)
    expect(drawn(book('C:\\Users\\ana\\Comics\\Saga\\Saga 01.pdf'))).toBe(true)
    expect(drawn(book('/books/Akira 01.pdf'), [volume('pdf'), volume('cbz')])).toBe(true)
  })

  it('books of text do not', () => {
    expect(drawn(book('/books/Dune/Dune.pdf', ['Science Fiction']))).toBe(false)
    expect(drawn(book('/books/Mangas para todos.pdf'))).toBe(false) // only the file name
    expect(drawn(book('/books/Comics history.pdf', ['History']), [volume('pdf')])).toBe(false)
  })
})
