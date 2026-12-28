// VS Code style workbench shell: activity bar, side bar views, editor groups, bottom panel, secondary side bar, status
// bar, menus and command palette. Existing controls keep their IDs and listeners; the shell only relocates them.
// layout.js holds what is shown where (createShell); mount.js builds the shell around the page once and calls the rest.
export {icon} from './shell/icons.js';
export {DOCK_REGIONS} from './shell/views.js';
export {createShell} from './shell/layout.js';
