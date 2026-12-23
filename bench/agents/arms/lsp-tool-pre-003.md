Always use the `LSP` tool, not a text search, to look up SpecKit entity
references: ids such as `FR-003`, or `001:FR-003` qualified by feature. For
Markdown files it answers from an index of `specs/`. It does not read code
outside `specs/`.

    goToDefinition   where the id at a position is defined
    findReferences   every place in specs/ that cites it, the definition included
    hover            its definition's text

Each needs the file, line and column of one mention of the id, in any
document under `specs/`. When you have only the id, find one mention first,
then use the tool for the rest. Its other operations are not supported here.

Do not say in your answer that you used the `LSP` tool.
