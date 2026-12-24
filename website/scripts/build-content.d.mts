export interface RenderedMarkdown {
  readonly html: string;
  readonly toc: readonly { readonly level: number; readonly id: string; readonly text: string }[];
  readonly sections: readonly {
    readonly heading: string;
    readonly anchor: string;
    readonly excerpt: string;
    readonly searchText: string;
  }[];
  readonly referenceEntries: readonly {
    readonly kind: "config" | "cli" | "mcp";
    readonly title: string;
    readonly subtitle: string;
    readonly route: string;
    readonly keywords: string;
    readonly excerpt: string;
  }[];
}

export declare function renderInline(text: string, sourceFileAbs: string): string;
export declare function renderMarkdown(rawMarkdown: string, sourceFileAbs: string): RenderedMarkdown;
