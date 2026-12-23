/// <reference types="vite/client" />
/** The little of WebGPU that this side needs to know; the engine does the rest. */
interface Navigator { readonly gpu?: { requestAdapter(): Promise<object | null> } }
