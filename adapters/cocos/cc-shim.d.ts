// Minimal `cc` module declaration for standalone typechecking of the Cocos
// adapter library and its samples outside the Cocos Creator editor.
//
// When the library is compiled *inside* a Cocos Creator 3.8 project, the
// editor resolves `import ... from 'cc'` to the real engine module with full
// types. This shim exists only so `tsc`/Node tests can typecheck the
// engine-facing module (MusterBox.ts) and the engine-facing samples
// (examples/cocos-*) without an engine install. The shim intentionally
// declares only the symbols the adapter and samples use; adding engine symbols
// here is a defect (the editor build is the source of truth).

declare module 'cc' {
  export const _decorator: {
    ccclass: (name?: string) => ClassDecorator;
    property: (...args: unknown[]) => PropertyDecorator;
  };

  export class Component {
    readonly node: import('cc').Node;
    enabled: boolean;
    protected onLoad?(): void;
    protected start?(): void;
    protected update?(deltaTime: number): void;
    protected onDestroy?(): void;
    getComponent<T>(type: new (...args: never[]) => T): T | null;
    addComponent<T>(type: new (...args: never[]) => T): T;
    scheduleOnce(callback: () => void, delay?: number): void;
  }

  /** UI label component (samples only; minimal engine shape). */
  export class Label extends Component {
    string: string;
  }

  export interface Node {
    getComponent<T>(type: new (...args: never[]) => T): T | null;
    addComponent<T>(type: new (...args: never[]) => T): T;
    getChildByName(name: string): Node | null;
  }

  export const director: {
    getScene(): Node | null;
    once(event: string, callback: (...args: unknown[]) => void): void;
  };
}
