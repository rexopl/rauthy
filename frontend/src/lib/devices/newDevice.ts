// A device connected with a code shows up on the list only once it has fetched its token, a few
// seconds after the parent allowed it. The device page leaves a note, and the list waits for it.
const KEY = 'santuNewDevice';

export const WAIT_MS = 60_000;
export const POLL_MS = 3_000;

export interface NewDevice {
    userId: string;
    /** IDs of the devices which were already there */
    known: string[];
    until: number;
}

export function expectNewDevice(userId: string, known: string[]) {
    try {
        let note: NewDevice = { userId, known, until: Date.now() + WAIT_MS };
        sessionStorage.setItem(KEY, JSON.stringify(note));
    } catch {
        // without storage the list is fetched only once
    }
}

export function expectedNewDevice(userId: string): undefined | NewDevice {
    try {
        let note: null | NewDevice = JSON.parse(sessionStorage.getItem(KEY) || 'null');
        if (note && note.userId === userId && note.until > Date.now()) {
            return note;
        }
    } catch {
        // no storage or not our value
    }
}

export function forgetNewDevice() {
    try {
        sessionStorage.removeItem(KEY);
    } catch {
        // no storage
    }
}
