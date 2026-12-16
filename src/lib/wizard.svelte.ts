import { setting } from './settings.svelte';
import { can } from './session.svelte';

/** Whether the setup wizard is on screen. */
export const wizard = $state({ open: false });

/** Opens the setup wizard (from Settings, or by itself after the first account is created). */
export function openWizard(): void { wizard.open = true; }
export function closeWizard(): void { wizard.open = false; }

/** True for someone allowed to change settings in a shop that has not been through the wizard yet. */
export function wizardPending(): boolean { return can('settings.edit') && setting('setup.wizardDone', '1') !== '1'; }
