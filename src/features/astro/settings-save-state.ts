import type {
  AstroSnapshot,
  NativeSetting,
  SettingsSave,
} from "../../lib/contracts";

/** The save while no headset setting may change: it runs or was not confirmed. */
export const saveLocks = (save: SettingsSave | null | undefined) =>
  save?.state === "saving" || save?.state === "unconfirmed";

/** What one group of settings says about the save. A save that locks the
 * settings is explained in every group; the rest only where the setting is. */
export function shownSave(
  save: SettingsSave | null | undefined,
  own: readonly NativeSetting[],
): SettingsSave | null {
  if (!save) return null;
  if (saveLocks(save)) return save;
  const mine = save.settings.filter(({ setting }) => own.includes(setting));
  if (mine.length === 0) return null;
  // The notice of a lost change is about this group; a save is about all of them.
  return save.state === "reverted" ? { ...save, settings: mine } : save;
}

/** Everything that would be saved is in this group, so there is nothing to list. */
export const savesDirectly = (
  save: SettingsSave,
  own: readonly NativeSetting[],
) => save.settings.every(({ setting }) => own.includes(setting));

/** The value of a setting while the save hides the reading of the headset. */
export const lockedValue = (
  save: SettingsSave | null | undefined,
  setting: NativeSetting,
) =>
  (saveLocks(save)
    ? save?.settings.find((item) => item.setting === setting)?.active
    : null) ?? null;

/** Only the state of the save changed: what the user is doing in another
 * control goes on. */
export function onlySaveChanged(previous: AstroSnapshot, next: AstroSnapshot) {
  const rest = (snapshot: AstroSnapshot) => {
    const locked = saveLocks(snapshot.settingsSave);
    const access = (value: AstroSnapshot["sidetoneAccess"]) => ({
      ...value,
      canWrite: value.canWrite || locked,
    });
    return JSON.stringify({
      ...snapshot,
      revision: 0,
      confirmedOperationId: null,
      settingsSave: null,
      sidetone: snapshot.sidetone?.active,
      noiseGate: snapshot.noiseGate?.active,
      alerts: snapshot.alerts?.active,
      sidetoneAccess: access(snapshot.sidetoneAccess),
      noiseGateAccess: access(snapshot.noiseGateAccess),
      alertsAccess: access(snapshot.alertsAccess),
    });
  };
  return rest(previous) === rest(next);
}
