# StockEasy - tutoriel complet

## Application et angle
StockEasy est une application locale de caisse, de stock et de gestion commerciale.
Suivre une journée de boutique fictive, de la configuration à la clôture, avec les vrais écrans de l'application. Ne pas confondre démonstration fonctionnelle et certification de la version native.

## Format et rythme
- 1920 x 1080, 16:9, 30 images/seconde.
- Tutoriel long demandé explicitement par l'utilisateur : la limite promotionnelle de 15 à 25 secondes de /brag ne convient pas. Viser 7 à 10 minutes, ajustées à la narration mesurée.
- Ton pédagogique, précis, sobre. Maintenir les écrans pendant les explications ; montrer les formulaires, actions et résultats.
- Accroche : StockEasy, une journée de gestion en boutique.
- Conclusion : contrôler les soldes, fermer la caisse, sauvegarder les données.

## Questions éditoriales
1. Application : caisse et gestion commerciale locale.
2. Message central : comprendre le circuit produit, stock, vente, règlement et contrôle.
3. Accroche visuelle : le vrai tableau de bord, renseigné avec des données fictives.
4. Matière principale : captures de l'interface courante avec le backend Rust en mémoire.
5. Durée minimale satisfaisante : plusieurs minutes, et non un survol promotionnel.
6. Ton : tutoriel professionnel en français.
7. Son : voix Siwis française, produite localement avec Kokoro.
8. Partage : un guide pratique en français, accessible avec des sous-titres arabes.
9. Parcours : créer un article, recevoir du stock, vendre, rembourser, facturer, régler et clôturer.

## Identité
- Fond : #eef1ef ; surface : #ffffff ; texte : #16201c.
- Accent : #0e6847 ; barre latérale : #12201a.
- Typographies du produit : Manrope et IBM Plex Sans. Police arabe embarquée pour la traduction.
- Logo : icône existante du projet, sans redessin.
- Ne pas recouvrir les contrôles avec les sous-titres : réserver une bande séparée.

## Storyboard
1. Présentation, première ouverture et connexion.
2. Navigation, tableau de bord et notifications.
3. Paramètres de l'entreprise, taxes, paiements et numérotation.
4. Utilisateurs, rôles et autorisations.
5. Catalogue : catégories, tarifs, articles, codes-barres et stock initial.
6. Clients : coordonnées, tarif, historique, dettes et règlements.
7. Stock : réception, ajustement, seuils et traçabilité.
8. Caisse : sélection, ouverture et mouvements d'espèces.
9. Vente : recherche, panier, quantités, remises et encaissement réparti.
10. Tickets, impression et remboursements.
11. Documents : brouillon, validation, conversion, règlement et annulation.
12. Clôture de caisse, rapprochement et rapport.
13. Journal financier et journal d'activité.
14. Modèles d'impression : formats, préréglages, éditeur et aperçu.
15. Préférences : thèmes, langues, arabe RTL et mot de passe.
16. Données locales, précautions de sauvegarde et conclusion.

Les scènes montrent successivement l'entrée, l'action et le résultat quand ce parcours est disponible. Les libellés exacts et limites sont vérifiés dans le code courant. Les données et personnes de démonstration sont fictives. Aucun identifiant secret ne figure dans les captures.

## Audio
Voix seule, volontairement sans musique ni effets répétitifs pour laisser toute la place aux explications et à la lecture de l'arabe. Pas de synchronisation musicale ni de visualisation audio. Les sous-titres traduisent les phrases françaises et suivent leurs fichiers audio individuels, plutôt qu'une estimation de débit.

## Voiceover script
Le script bilingue détaillé est conservé dans `tutorial-script.json`, source éditable de la narration, des sous-titres et des chapitres. Les durées finales sont calculées à partir des WAV réellement générés.