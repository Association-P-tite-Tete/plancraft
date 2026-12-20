# MCP distant : autorisation (S02.9)

Le serveur MCP de PlanCraft peut être exposé sur un serveur, protégé par l'autorisation de la
spécification MCP 2026-07-28 (OAuth 2.1). Sans autorisation, il ne sert que la boucle locale.

## Côté serveur

```sh
plancraft-cli mcp --http 0.0.0.0:8765 \
  --auth https://auth.example.org \
  --resource https://plans.example.org/mcp
```

- `--auth` : émetteur des jetons (serveur d'autorisation externe). Ses métadonnées sont lues
  (RFC 8414 puis OpenID Connect), leur `issuer` doit être identique, ses clés (`jwks_uri`) sont
  gardées une heure et relues quand un jeton porte une clé inconnue (rotation).
- `--resource` : URL publique et canonique de la ressource (audience des jetons), derrière le
  mandataire HTTPS. Par défaut `http://<adresse>/mcp`.
- Métadonnées de ressource protégée (RFC 9728) : `/.well-known/oauth-protected-resource/mcp` et
  `/.well-known/oauth-protected-resource`.
- Toute requête `/mcp` sans jeton valide reçoit `401` avec
  `WWW-Authenticate: Bearer resource_metadata="…"`. Un jeton est valide s'il est signé par
  l'émetteur (RS256/384/512, PS256/384/512, ES256/384, EdDSA ; jamais `none` ni HMAC), émis par
  lui (`iss`), pour cette ressource (`aud`, RFC 8707) et non expiré (tolérance 60 s). Le jeton
  n'est lu que dans l'en-tête `Authorization`.
- Sans `--auth`, une adresse hors de la boucle locale est refusée au démarrage. stdio n'est
  jamais concerné.

## Côté client (bureau, CLI)

Le client intégré (`plancraft_mcp::auth::client`) :

1. lit le défi du 401, puis les métadonnées de la ressource et de son émetteur ;
2. refuse un émetteur sans PKCE S256 ou sans documents de métadonnées de client
   (`client_id_metadata_document_supported`) : **jamais d'enregistrement dynamique** ;
3. s'identifie par l'URL de son document de métadonnées (CIMD) ;
4. ouvre le navigateur du système avec PKCE S256, `state` et `resource`, retour sur
   `http://127.0.0.1:<port>/callback` ;
5. vérifie `iss` dans la réponse (RFC 9207, comparaison exacte, erreurs comprises) avant
   d'échanger le code.

## Document de métadonnées de client (CIMD)

Fichier source : `crates/plancraft-mcp/cimd/plancraft.json`. Il doit être publié tel quel, en
HTTPS, à l'URL de son `client_id` :

`https://plancraft.ptitetete.org/.well-known/oauth-client/plancraft.json`

Le site le sert depuis la copie `site/public/.well-known/oauth-client/plancraft.json` (type
`application/json`). Le workflow `Site` échoue si la copie diffère de la source : après toute
modification du fichier source, recopier-le dans `site/public/.well-known/oauth-client/`.

`application_type: native`, `token_endpoint_auth_method: none`, adresses de retour de boucle
locale (le port est libre, RFC 8252 §7.3).

## Sources

- Spécification MCP 2026-07-28, Autorisation :
  https://modelcontextprotocol.io/specification/2026-07-28/basic/authorization
- RFC 9728 (métadonnées de ressource protégée), RFC 8414, RFC 8707, RFC 9207, RFC 7636 (PKCE),
  RFC 6750, RFC 8252 ; brouillon IETF « OAuth Client ID Metadata Document ».
