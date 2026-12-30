import { fetchPost, type IResponse } from '$api/fetch';

// `onError` is for callers which have no request of their own afterwards to report the problem.
export async function fetchSolvePow(
    onError?: (res: IResponse<string>) => void,
): Promise<string | undefined> {
    // spawn the worker in advance so it can async load the wasm already
    let worker = new Worker(new URL('../workers/pow.ts', import.meta.url));

    let res = await fetchPost<string>('/auth/v1/pow');
    if (res.text) {
        let challenge = res.text;
        return await new Promise(resolve => {
            if (!worker) {
                worker = new Worker(new URL('../workers/pow.ts', import.meta.url));
            }

            worker.onmessage = ev => {
                resolve(ev.data as string);
            };
            worker.postMessage(challenge);
        });
    } else {
        console.error(res.error);
        onError?.(res);
    }
}
