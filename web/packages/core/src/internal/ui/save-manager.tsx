/**
 * @returns The HTMLElement containing the list of save files
 */
export function SaveManager() {
    return (
        <div
            id="save-manager"
            class="modal hidden"
            role="dialog"
            aria-modal="true"
            data-i18n-aria-label-key="save-manager-dialog"
        >
            <div id="modal-area" class="modal-area">
                <button
                    type="button"
                    class="close-modal"
                    aria-label="Close"
                    data-i18n-aria-label-key="close-modal"
                ></button>
                <div class="general-save-options">
                    <button
                        type="button"
                        class="modal-button"
                        data-i18n-key="save-backup-all"
                    ></button>
                </div>
                <table id="local-saves"></table>
            </div>
        </div>
    );
}
