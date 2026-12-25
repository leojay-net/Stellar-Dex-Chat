import { readdirSync, readFileSync } from 'node:fs';
import path from 'node:path';
import ts from 'typescript';

const sourceRoot = path.resolve(__dirname, '..');
const english = JSON.parse(
  readFileSync(path.join(sourceRoot, 'locales', 'en.json'), 'utf8'),
) as Record<string, unknown>;

function getSourceFiles(directory: string): string[] {
  return readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const entryPath = path.join(directory, entry.name);
    if (entry.isDirectory()) {
      return entry.name === '__tests__' ? [] : getSourceFiles(entryPath);
    }

    return /\.(?:ts|tsx)$/.test(entry.name) &&
      !/\.(?:test|spec)\.(?:ts|tsx)$/.test(entry.name)
      ? [entryPath]
      : [];
  });
}

function getTranslationValue(key: string): unknown {
  let value: unknown = english;

  for (const part of key.split('.')) {
    if (
      typeof value !== 'object' ||
      value === null ||
      !Object.prototype.hasOwnProperty.call(value, part)
    ) {
      return undefined;
    }
    value = (value as Record<string, unknown>)[part];
  }

  return value;
}

describe('English translation keys', () => {
  it('resolves literal t() keys to strings and flags dynamic keys for review', () => {
    const usedKeys = new Map<string, string[]>();
    const manualReview: string[] = [];

    for (const filePath of getSourceFiles(sourceRoot)) {
      const source = ts.createSourceFile(
        filePath,
        readFileSync(filePath, 'utf8'),
        ts.ScriptTarget.Latest,
        true,
        filePath.endsWith('.tsx') ? ts.ScriptKind.TSX : ts.ScriptKind.TS,
      );
      const relativePath = path
        .relative(sourceRoot, filePath)
        .replace(/\\/g, '/');

      const visit = (node: ts.Node) => {
        if (
          ts.isCallExpression(node) &&
          ts.isIdentifier(node.expression) &&
          node.expression.text === 't'
        ) {
          const argument = node.arguments[0];
          if (
            argument &&
            (ts.isStringLiteral(argument) ||
              ts.isNoSubstitutionTemplateLiteral(argument))
          ) {
            const locations = usedKeys.get(argument.text) ?? [];
            const { line } = source.getLineAndCharacterOfPosition(
              argument.getStart(source),
            );
            locations.push(`${relativePath}:${line + 1}`);
            usedKeys.set(argument.text, locations);
          } else {
            const { line } = source.getLineAndCharacterOfPosition(
              (argument ?? node).getStart(source),
            );
            manualReview.push(`${relativePath}:${line + 1}`);
          }
        }

        ts.forEachChild(node, visit);
      };

      visit(source);
    }

    const missingKeys = [...usedKeys.entries()]
      .filter(([key]) => typeof getTranslationValue(key) !== 'string')
      .map(([key, locations]) => `${key} (${locations.join(', ')})`);

    if (manualReview.length > 0) {
      process.stderr.write(
        'Review non-literal t() calls manually:\n' +
          manualReview.map((location) => `  ${location}`).join('\n') +
          '\n',
      );
    }

    if (missingKeys.length > 0) {
      throw new Error(
        'Missing English translation keys:\n' +
          missingKeys.map((key) => `  ${key}`).join('\n'),
      );
    }

    expect(missingKeys).toEqual([]);
  });
});
