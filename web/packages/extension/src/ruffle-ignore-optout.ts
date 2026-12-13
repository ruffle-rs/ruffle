// This entry point is selected by the extension when its ignore-opt-out
// option is enabled. Its module-local setting cannot be changed through the
// page-visible RufflePlayer configuration.
import { setIgnoreOptOut } from "ruffle-core/dist/opt-out.js";
import "./ruffle.js";

setIgnoreOptOut(true);
