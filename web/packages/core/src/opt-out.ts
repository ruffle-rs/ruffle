/**
 * Whether the extension has chosen to ignore page opt-outs.
 *
 * This state is deliberately kept outside of RufflePlayer.config, which is
 * accessible to scripts running on the page.
 */
let ignoreOptOut = false;

/**
 * Set the extension's opt-out policy for this Ruffle bundle.
 *
 * The extension's ignore-opt-out bundle calls this before processing page
 * messages. It is not exposed through the public Ruffle API.
 *
 * @param ignore Whether to ignore data-ruffle-optout attributes.
 */
export function setIgnoreOptOut(ignore: boolean): void {
    ignoreOptOut = ignore;
}

/**
 * Check whether an element or one of its ancestors opts out of Ruffle.
 *
 * The attribute is checked when the element is considered for polyfilling.
 * Adding it after an element has already been replaced does not restore that
 * element to its native form.
 *
 * @param element The native Flash element to check.
 * @returns Whether the element is in an opt-out subtree.
 */
export function hasOptOut(element: Element): boolean {
    return !ignoreOptOut && element.closest("[data-ruffle-optout]") !== null;
}
