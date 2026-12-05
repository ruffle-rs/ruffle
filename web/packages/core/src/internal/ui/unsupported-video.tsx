/**
 * @returns The HTMLElement that displays video with an unsupported codec
 */
export function UnsupportedVideo() {
    return (
        <div
            id="video-modal"
            class="modal hidden"
            role="dialog"
            aria-modal="true"
            data-i18n-aria-label-key="unsupported-video-dialog"
        >
            <div class="modal-area">
                <button
                    type="button"
                    class="close-modal"
                    aria-label="Close"
                    data-i18n-aria-label-key="close-modal"
                ></button>
                <div id="video-holder"></div>
            </div>
        </div>
    );
}
