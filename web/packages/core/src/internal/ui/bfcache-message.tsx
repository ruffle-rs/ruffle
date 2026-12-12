/**
 * @returns The HTMLElement containing the bfcache restoration message modal
 */
export function BfcacheMessage() {
    return (
        <div id="bfcache-message-modal" class="modal hidden">
            <div class="modal-area">
                <span class="close-modal"></span>
                <div id="bfcache-message-text"></div>
            </div>
        </div>
    );
}
