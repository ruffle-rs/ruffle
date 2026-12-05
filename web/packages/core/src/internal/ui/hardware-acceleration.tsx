/**
 * @returns The HTMLElement containing the hardware acceleration modal
 */
export function HardwareAcceleration() {
    return (
        <div
            id="hardware-acceleration-modal"
            class="modal hidden"
            role="dialog"
            aria-modal="true"
            data-i18n-aria-label-key="hardware-acceleration-dialog"
        >
            <div class="modal-area">
                <button
                    type="button"
                    class="close-modal"
                    aria-label="Close"
                    data-i18n-aria-label-key="close-modal"
                ></button>
                <span
                    id="acceleration-text"
                    data-i18n-key="enable-hardware-acceleration"
                ></span>
                <a
                    href="https://github.com/ruffle-rs/ruffle/wiki/Frequently-Asked-Questions-For-Users#chrome-hardware-acceleration"
                    target="_blank"
                    class="modal-button"
                    data-i18n-key="enable-hardware-acceleration-link"
                ></a>
            </div>
        </div>
    );
}
