# MCP server (S02.3, S22.7): texts shown to the assistant, in the language of the request.

mcp-instructions = Each tool is a PlanCraft command. Open or create a project (project.open, project.new), then pass the returned `doc` identifier to the following tools. The plancraft://commands and plancraft://schema/project resources describe the commands and the format; plancraft://guides/trace-from-plan gives the procedure for tracing an existing plan. Answer the user in their language; tool names, parameter names and error codes stay in English. To get descriptions and messages in another language, add the `io.plancraft/locale` key (fr, en) to the `_meta` of each request.
mcp-resource-commands = PlanCraft command catalogue
mcp-resource-schema = JSON Schema of project.json
mcp-resource-instructions = Instructions for the assistant
mcp-unknown_tool = unknown tool: { $name }
mcp-unknown_resource = unknown resource: { $uri }
mcp-confirm-description = ask: ask the user to confirm; auto: apply the default choice without asking
mcp-confirm-unknown = unknown value: { $value } (auto or ask)

mcp-guide-trace-from-plan = Procedure for tracing an existing plan
