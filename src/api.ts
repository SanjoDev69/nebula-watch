import { invoke } from '@tauri-apps/api/core';
export const call = <T = any>(op:string, params:Record<string,any> = {}) => invoke<T>('action',{op,params});
