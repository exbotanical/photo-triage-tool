// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

/** A promise that a test resolves. */
export class Gate {
  readonly promise: Promise<void>
  private release?: () => void

  constructor() {
    this.promise = new Promise(resolve => {
      this.release = resolve
    })
  }

  open(): void {
    this.release?.()
  }
}
