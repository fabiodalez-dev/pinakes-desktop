# LibraryThing in Pinakes Desktop

## Connect a personal account

1. Sign in at [LibraryThing Developer Hub](https://www.librarything.com/developer) and open [Your Tokens](https://www.librarything.com/developer/tokens).
2. In Pinakes, open **Manage → Settings → Import services → LibraryThing**. Paste your personal developer token and choose **Save and test**. The test sends the fixed example ISBN 0441172717.
3. To stop using the service, turn it off in the list of sources and save. To remove the token, clear the field and save. A library works without a token.

The token is stored in the local library database alongside the other service keys. The interface reads back a mask. A normal Pinakes backup or export excludes the token. A direct copy of the database can contain it. Keep the original file private. Devices on the home network cannot use the token.

## Look up a title

- **Other editions** sends one ISBN to [thingISBN](https://www.librarything.com/developer/documentation/thingapis). When there is no ISBN, thingTitle searches for the closest match by title. Check the result before using it. Other editions can be in other languages. Selecting a code fills the Add form for review. Previewing a cover requests that specific ISBN from Open Library. Saving it is optional and available only for an item without a cover.
- **Similar titles** sends an ISBN or UPC to [Multi-Recommendations](https://www.librarything.com/developer/documentation/multirecommendations).
- **Browse → Reading → Discover** accepts a description for [Talpa Search](https://www.librarything.com/developer/documentation/talpa). A query can describe the plot, a scene, the subject or the approximate period.
- Recommendations and search results use titles from the local library first. The Open Library checkbox lets Pinakes look up titles by ISBN. Uncheck it to keep just the identifiers and links. Turning off Open Library in Settings blocks its lookups too.

Requests start only on a user action. The [API terms](https://www.librarything.com/developer/terms) specify non-commercial use unless separately permitted and a maximum of one request per second. The free daily allowances in the documentation are 25 requests for Multi-Recommendations and 50 for Talpa. The service enforces the account's quota. A Lightweight API error can mean either an invalid token or an exhausted quota.

## Reviews, covers and personal records

The work page links to community reviews and covers when a LibraryThing work ID is available. The [developer hub](https://www.librarything.com/developer) does not provide a bibliographic data or cover download API. The [reviews and ratings feed](https://api.librarything.com/services/feeds/reviews_ratings) requires separate access. Pinakes uses the existing cover providers for local images.

For your own books and reviews use LibraryThing’s export feature and import the TSV file in **Manage → Import and export**. No account password is required.
