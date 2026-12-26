Always use the `LSP` tool, not a text search, to look up SpecKit entity
references: ids such as `FR-003`, or `001:FR-003` qualified by feature. For
Markdown files it answers from an index of `specs/`. It does not read code
outside `specs/`.

    workspaceSymbol  the file and line that define the id in `query`, such as `001:FR-003`;
                     `FR-003` finds it in every feature, `001` every id that feature defines
    findReferences   every place in specs/ that cites the id at a position, the definition included
    goToDefinition   where the id at a position is defined
    hover            its definition's text

When you have only an id, start with `workspaceSymbol`; its line and character
can be 1. The others need the line and column of the id itself, in its
definition or any other mention. A definition's id is usually at column 5, as in
`- **FR-003**`, and a task's at column 7. The tool's other operations are not
supported here.

Do not say in your answer that you used the `LSP` tool.
