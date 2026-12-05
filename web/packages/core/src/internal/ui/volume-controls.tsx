/**
 * @returns The HTMLElement that can be used to modify the SWF volume
 */
export function VolumeControls() {
    return (
        <div
            id="volume-controls-modal"
            class="modal hidden"
            role="dialog"
            aria-modal="true"
            data-i18n-aria-label-key="volume-controls-dialog"
        >
            <div class="modal-area">
                <div id="volume-controls">
                    <button
                        type="button"
                        id="volume-mute"
                        data-i18n-title-key="volume-controls-unmute"
                        data-i18n-aria-label-key="volume-controls-unmute"
                    ></button>
                    <button
                        type="button"
                        id="volume-min"
                        data-i18n-title-key="volume-controls-mute"
                        data-i18n-aria-label-key="volume-controls-mute"
                    ></button>
                    <button
                        type="button"
                        id="volume-mid"
                        data-i18n-title-key="volume-controls-mute"
                        data-i18n-aria-label-key="volume-controls-mute"
                    ></button>
                    <button
                        type="button"
                        id="volume-max"
                        data-i18n-title-key="volume-controls-mute"
                        data-i18n-aria-label-key="volume-controls-mute"
                    ></button>
                    <input
                        id="volume-slider"
                        type="range"
                        data-i18n-aria-label-key="volume-controls-volume-slider"
                        min="0"
                        max="100"
                        step="1"
                    />
                    <span id="volume-slider-text"></span>
                    <button
                        type="button"
                        class="close-modal"
                        aria-label="Close"
                        data-i18n-aria-label-key="close-modal"
                    ></button>
                </div>
            </div>
        </div>
    );
}
