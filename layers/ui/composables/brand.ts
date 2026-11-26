import wordmark from '../assets/brand/wordmark.png'

/**
 * The mark of `assets/brand/mark.svg` as paths, for drawing it on a canvas in any colour.
 * A test keeps the two in step.
 */
export const BRAND_MARK = {
  /** x, y, width, height */
  viewBox: [316, 195, 392, 634] as const,
  /** The outer shape with its slot cut out (even-odd). */
  body: 'M465.5 195.5H501A149 149 0 0 1 579.5 217.8A75 75 0 0 1 708 270.5V753.5A75 75 0 0 1 579.5 806.2A149 149 0 0 1 501 828.5H465.5A149 149 0 0 1 316.5 679.5V344.5A149 149 0 0 1 465.5 195.5ZM465.5 287.5A57 57 0 0 0 408.5 344.5V679.5A57 57 0 0 0 465.5 736.5H501A57 57 0 0 0 558 679.5V344.5A57 57 0 0 0 501 287.5Z',
  dot: { cx: 483.25, cy: 565, r: 46 },
} as const

/** The lettering on transparent; use it as a mask to colour it. */
export const BRAND_WORDMARK = { url: wordmark } as const
