/** What the drawings of an audiobook (a CD, a cassette) need to know. */
export interface AudioArtProps {
  title: string
  author?: string
  /** The cover, or nothing when it has none. */
  art?: string | null
  /** How much has been heard, 0 to 1. */
  progress?: number
  playing?: boolean
}

/** "classic" is a cover like those of books. */
export type AudioLook = 'disc' | 'cassette' | 'classic'

/** Width / height of each one. */
export const AUDIO_RATIO: Record<AudioLook, number> = { disc: 232 / 200, cassette: 200 / 128, classic: 2 / 3 }
