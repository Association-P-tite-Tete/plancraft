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
