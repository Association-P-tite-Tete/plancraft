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

# Project view in the AI client (S02.8, MCP Apps).
mcp-app-summary = Project “{ $name }”: { $levels } level(s), { $walls } wall(s), { $openings } opening(s), { $rooms } room(s). { $mode ->
        [plan] Plan view.
       *[other] 3D view.
    }
mcp-app-title = PlanCraft project view
mcp-app-mode-plan = Plan
mcp-app-mode-3d = 3D
mcp-app-loading = Loading the view…
mcp-app-waiting = Waiting for the project…
mcp-app-hint-plan = Click an object to point it out to the assistant.
mcp-app-hint-3d = Drag to orbit around the project; click an object to point it out.
mcp-app-nothing = No object here.
mcp-app-selected = Selected: { $category } { $id }
mcp-app-context = In the PlanCraft view, the person selected object { $id } (type { $category }).
mcp-app-error = The view could not be loaded: { $message }

# Remote MCP authorization (S02.9). { $detail }: URL, field or algorithm involved.
mcp-auth-protected = Protected resource { $resource }, tokens from issuer { $issuer }.
mcp-auth-not-loopback = { $address } is not a loopback address: add --auth <issuer> to serve MCP on the network.
mcp-auth-invalid-url = Invalid address: { $detail }
mcp-auth-insecure-url = HTTPS is required outside the loopback interface: { $detail }
mcp-auth-network-error = Connection failed: { $detail }
mcp-auth-http-error = Unexpected response: { $detail }
mcp-auth-token-error = The authorization server issued no token: { $detail }
mcp-auth-issuer-mismatch = Response from another authorization server than the expected one. { $detail }
mcp-auth-issuer-metadata-not-found = No metadata for authorization server { $detail }.
mcp-auth-issuer-missing = Authorization response without the iss parameter, although the server advertises it.
mcp-auth-invalid-issuer = Incomplete authorization server metadata: { $detail } missing.
mcp-auth-jwks-not-found = Authorization server keys not found: { $detail }
mcp-auth-resource-metadata-not-found = No protected resource metadata for { $detail }.
mcp-auth-resource-mismatch = The server advertises another resource: { $detail }
mcp-auth-invalid-resource-metadata = Incomplete resource metadata: { $detail } missing.
mcp-auth-resource-fragment = The resource URL must not contain a fragment: { $detail }
mcp-auth-pkce-unsupported = Authorization server { $detail } does not advertise PKCE S256.
mcp-auth-cimd-unsupported = Authorization server { $detail } does not accept client ID metadata documents.
mcp-auth-invalid-redirect-uri = Redirect URI refused: { $detail } (http://127.0.0.1:<port>/callback expected).
mcp-auth-state-mismatch = Unexpected authorization response (different state).
mcp-auth-authorization-denied = Authorization denied: { $detail }
mcp-auth-invalid-response = Authorization response without { $detail }.
mcp-auth-token-malformed = Malformed access token.
mcp-auth-algorithm-refused = Signature algorithm refused: { $detail }
mcp-auth-key-unsuitable = Key unsuitable for the token: { $detail }
mcp-auth-invalid-key = Invalid authorization server key: field { $detail } missing.
mcp-auth-key-unknown = Token signed by an unknown key.
mcp-auth-signature-invalid = Invalid token signature.
mcp-auth-issuer-unexpected = Token issued by another authorization server.
mcp-auth-invalid-audience = Token issued for another resource.
mcp-auth-token-no-expiry = Token without an expiry date.
mcp-auth-token-expired = Token expired.
mcp-auth-token-not-yet-valid = Token not yet valid.
mcp-auth-internal-error = Internal error: { $detail }
