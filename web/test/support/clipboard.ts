// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

/** A clipboard that records what the page writes, or refuses while `denied` is set. */
export class FakeClipboard implements Pick<Clipboard, 'writeText'> {
  readonly written: string[] = []
  denied = false

  async writeText(text: string): Promise<void> {
    if (this.denied) {
      throw new DOMException('Write permission denied', 'NotAllowedError')
    }
    this.written.push(text)
  }
}
