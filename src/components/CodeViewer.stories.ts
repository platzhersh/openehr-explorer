import type { Meta, StoryObj } from "@storybook/vue3-vite";
import CodeViewer from "./CodeViewer.vue";

const meta: Meta<typeof CodeViewer> = {
  title: "Components/CodeViewer",
  component: CodeViewer,
  tags: ["autodocs"],
  parameters: {
    docs: {
      description: {
        component:
          "Syntax-highlighted Python / JavaScript display (ADR-0021 approach, like BashViewer): the text is tokenized once in `src/lib/code.ts` and rendered as plain spans. Used for the Python and JavaScript tabs of the Request Inspector's Copy as code panel.",
      },
    },
  },
};

export default meta;
type Story = StoryObj<typeof CodeViewer>;

const PYTHON = [
  "# generated with openEHR Explorer – openehr-explorer.dev",
  "# pip install oehrpy",
  "import asyncio",
  "import os",
  "",
  "from oehrpy.client import EHRBaseClient",
  "",
  "",
  "async def main() -> None:",
  "    async with EHRBaseClient(",
  '        "https://cdr.example.org/ehrbase",',
  '        username=os.environ["CDR_USER"],',
  '        password=os.environ["CDR_PASSWORD"],',
  "    ) as client:",
  '        aql = """SELECT e/ehr_id/value FROM EHR e LIMIT 10"""',
  "        result = await client.query(aql)",
  "        print(result.as_dicts())",
  "",
  "",
  "asyncio.run(main())",
].join("\n");

const JAVASCRIPT = [
  "// generated with openEHR Explorer – openehr-explorer.dev",
  "const credentials = Buffer.from(",
  "  `${process.env.CDR_USER}:${process.env.CDR_PASSWORD}`,",
  ').toString("base64");',
  "",
  'const response = await fetch("https://cdr.example.org/ehrbase/rest/openehr/v1/query/aql", {',
  '  method: "POST",',
  "  headers: {",
  '    "content-type": "application/json",',
  '    "Authorization": `Basic ${credentials}`,',
  "  },",
  '  body: JSON.stringify({ q: "SELECT e/ehr_id/value FROM EHR e LIMIT 10" }),',
  "});",
  "if (!response.ok) throw new Error(`HTTP ${response.status}`);",
  "console.log(await response.text());",
].join("\n");

export const Python: Story = {
  args: { code: PYTHON, language: "python" },
};

export const JavaScript: Story = {
  args: { code: JAVASCRIPT, language: "javascript" },
};

export const WithoutLineNumbers: Story = {
  args: { code: PYTHON, language: "python", showLineNumbers: false },
};

export const Empty: Story = {
  args: { code: "", language: "python" },
};
