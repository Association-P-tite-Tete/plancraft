# Serveur MCP (S02.3, S22.7) : textes montrés à l'assistant, dans la langue de la requête.

mcp-instructions = Chaque outil est une commande PlanCraft. Ouvrir ou créer un projet (project.open, project.new), puis passer l'identifiant `doc` renvoyé aux outils suivants. Les ressources plancraft://commands et plancraft://schema/project décrivent les commandes et le format ; plancraft://guides/trace-from-plan donne la procédure pour décalquer un plan existant. Réponds à l'utilisateur dans sa langue ; les noms d'outils, de paramètres et les codes d'erreur restent en anglais. Pour recevoir descriptions et messages dans une autre langue, ajoute la clé `io.plancraft/locale` (fr, en) au `_meta` de chaque requête.
mcp-resource-commands = Catalogue des commandes PlanCraft
mcp-resource-schema = Schéma JSON de project.json
mcp-resource-instructions = Consignes pour l'assistant
mcp-unknown_tool = outil inconnu : { $name }
mcp-unknown_resource = ressource inconnue : { $uri }
mcp-confirm-description = ask : demander la validation de l'utilisateur ; auto : appliquer le choix par défaut sans demander
mcp-confirm-unknown = valeur inconnue : { $value } (auto ou ask)

mcp-guide-trace-from-plan = Procédure de décalque d'un plan existant

# Vue du projet dans le client IA (S02.8, MCP Apps).
mcp-app-summary = Projet « { $name } » : { $levels } niveau(x), { $walls } mur(s), { $openings } ouverture(s), { $rooms } pièce(s). { $mode ->
        [plan] Vue plan.
       *[other] Vue 3D.
    }
mcp-app-title = Vue du projet PlanCraft
mcp-app-mode-plan = Plan
mcp-app-mode-3d = 3D
mcp-app-loading = Chargement de la vue…
mcp-app-waiting = En attente du projet…
mcp-app-hint-plan = Cliquez un objet pour le désigner à l'assistant.
mcp-app-hint-3d = Faites glisser pour tourner autour du projet ; cliquez un objet pour le désigner.
mcp-app-nothing = Aucun objet à cet endroit.
mcp-app-selected = Sélection : { $category } { $id }
mcp-app-context = La personne a sélectionné dans la vue PlanCraft l'objet { $id } (type { $category }).
mcp-app-error = La vue n'a pas pu être chargée : { $message }

# Autorisation du MCP distant (S02.9). { $detail } : URL, champ ou algorithme en cause.
mcp-auth-protected = Ressource protégée { $resource }, jetons de l'émetteur { $issuer }.
mcp-auth-not-loopback = { $address } n'est pas une adresse de boucle locale : ajoutez --auth <émetteur> pour servir MCP sur le réseau.
mcp-auth-invalid-url = Adresse invalide : { $detail }
mcp-auth-insecure-url = HTTPS obligatoire hors de la boucle locale : { $detail }
mcp-auth-network-error = Échec de la connexion : { $detail }
mcp-auth-http-error = Réponse inattendue : { $detail }
mcp-auth-token-error = Le serveur d'autorisation n'a pas délivré de jeton : { $detail }
mcp-auth-issuer-mismatch = Réponse d'un autre serveur d'autorisation que celui attendu. { $detail }
mcp-auth-issuer-metadata-not-found = Aucune métadonnée pour le serveur d'autorisation { $detail }.
mcp-auth-issuer-missing = Réponse d'autorisation sans paramètre iss, alors que le serveur l'annonce.
mcp-auth-invalid-issuer = Métadonnées du serveur d'autorisation incomplètes : { $detail } manquant.
mcp-auth-jwks-not-found = Clés du serveur d'autorisation introuvables : { $detail }
mcp-auth-resource-metadata-not-found = Aucune métadonnée de ressource protégée pour { $detail }.
mcp-auth-resource-mismatch = Le serveur annonce une autre ressource : { $detail }
mcp-auth-invalid-resource-metadata = Métadonnées de ressource incomplètes : { $detail } manquant.
mcp-auth-resource-fragment = L'URL de la ressource ne doit pas contenir de fragment : { $detail }
mcp-auth-pkce-unsupported = Le serveur d'autorisation { $detail } n'annonce pas PKCE S256.
mcp-auth-cimd-unsupported = Le serveur d'autorisation { $detail } n'accepte pas les documents de métadonnées de client.
mcp-auth-invalid-redirect-uri = Adresse de retour refusée : { $detail } (http://127.0.0.1:<port>/callback attendu).
mcp-auth-state-mismatch = Réponse d'autorisation inattendue (state différent).
mcp-auth-authorization-denied = Autorisation refusée : { $detail }
mcp-auth-invalid-response = Réponse d'autorisation sans { $detail }.
mcp-auth-token-malformed = Jeton d'accès mal formé.
mcp-auth-algorithm-refused = Algorithme de signature refusé : { $detail }
mcp-auth-key-unsuitable = Clé inadaptée au jeton : { $detail }
mcp-auth-invalid-key = Clé du serveur d'autorisation invalide : champ { $detail } manquant.
mcp-auth-key-unknown = Jeton signé par une clé inconnue.
mcp-auth-signature-invalid = Signature du jeton invalide.
mcp-auth-issuer-unexpected = Jeton émis par un autre serveur d'autorisation.
mcp-auth-invalid-audience = Jeton émis pour une autre ressource.
mcp-auth-token-no-expiry = Jeton sans date d'expiration.
mcp-auth-token-expired = Jeton expiré.
mcp-auth-token-not-yet-valid = Jeton pas encore valable.
mcp-auth-internal-error = Erreur interne : { $detail }
