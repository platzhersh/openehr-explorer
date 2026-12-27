---
# Stays a draft: the four screenshots are missing, and it has not been run on a
# hosted sandbox (only on a local EHRbase 2.7.0). See OEH-198.
title: "Run the Beginner's Guide in openEHR Explorer"
description: "Store and query your first openEHR data without writing HTTP requests: Martin Koch's pizza example from A Total Beginner's Guide, run in openEHR Explorer."
pubDate: 2026-12-26
tags: [openEHR, tutorial, AQL]
draft: true
---

Store and query your first openEHR data without writing a single HTTP request. This tutorial takes the pizza example from Dr Martin Koch’s *A Total Beginner’s Guide to openEHR Clinical Knowledge Modelling* and runs its server chapters (7 to 10) in openEHR Explorer, a free, open-source desktop app.

## Before you start

By the end you will have uploaded a template, recorded an order and a review, changed a record without losing its history, and queried it all with AQL. You need no programming experience, but you should know what archetypes and templates are; parts 1 and 2 of the guide explain both.

You need:

- **openEHR Explorer** for macOS, Windows or Linux: [installation instructions](https://openehr-explorer.dev/docs.html#installation).
- **The guide’s example files**: [download the zip](https://github.com/martinkochdesign/a-total-beginners-guide-to-openehr-clinical-knowledge-modelling/raw/main/docs/A_total_beginners_guide_Example_files.zip) and unpack it. You will use the `.opt` files.
- **A test server**, set up in step 1.

**Use invented data only.** Public sandboxes are shared, and other people can see what you store there.

Each step matches a section of the guide, so you can keep both open side by side:

| Guide section | In Postman | In openEHR Explorer |
| --- | --- | --- |
| 7.2 Server status | GET request | Test Connection |
| 8.1 List templates | GET request | Templates |
| 8.2 Upload a template | POST with XML body | Upload Template |
| 9.1 Example composition | GET request | Example tab |
| 9.2 Create an EHR | POST request | New EHR |
| 9.4 Commit a composition | POST with JSON body | New Composition form |
| 9.5 Retrieve a composition | GET request | Composition viewer |
| 9.6 Modify a composition | PUT with If-Match header | Edit composition |
| 10 Query with AQL | POST with JSON body | AQL Runner |

Section 9.3 of the guide builds a composition’s JSON by hand. The app fills in that structure for you, so read 9.3 there and compare it with what you see in step 5.

## Step 1: Connect to a test server

A Clinical Data Repository (CDR) is the server that stores openEHR data. Pick one:

| Server | Sign-up | Good to know |
| --- | --- | --- |
| EHRbase Sandbox ([add to app](/open.html?action=add-sandbox&preset=ehrbase_public&src=guide)) | Free account from the [sandbox portal](https://sandkiste.ehrbase.org/register) | The server used in the guide; reset periodically |
| FerroEHR Sandbox ([add to app](/open.html?action=add-sandbox&preset=ferroehr_public&src=guide)) | None, shared demo login | Wiped every night |
| EHRbase (local Docker) ([add to app](/open.html?action=add-sandbox&preset=ehrbase_local&src=guide)) | None, needs Docker | Private to you; see [local setup](https://openehr-explorer.dev/docs.html#sandbox) |

1. Open **Servers** in the sidebar.
2. Under **Try a sandbox**, click **Set up** next to your server, or follow its **add to app** link above. The address is filled in for you.
3. Enter the username and password. The form tells you where to get them.
4. Click **Test Connection**, then **Save**.
5. Select the new server in the switcher at the top of the sidebar.

**Check:** the **Overview** page shows how many EHRs, compositions and templates the server holds.

> **Screenshot missing:** Servers view with the sandbox list.

## Step 2: Upload the templates

A CDR only accepts data that follows a template it already knows. So the templates go first.

1. Open **Templates** and click **Upload Template**.
2. Drop in `Online_Customer_Order_v0.opt`.
3. Repeat with `Customer_Review_v0.opt`.

On a shared sandbox, someone may have uploaded these templates before you. If the app says a template already exists, cancel and use the one that is there.

Now click `Online_Customer_Order_v0` and look through its tabs:

- **OPT Tree** shows the model you built in part 2, with readable names.
- **OPT XML** shows the same template as the file the server received.
- **Example** asks the server for a sample composition when you click **Show example**. Its values are random, so use it to study the structure.

**Check:** find *Pizza Name* in the tree. It is a coded value, so only the choices listed in the model are allowed. Open the **Web Template** tab and search for `Semantic Quattro`: which other two pizzas can a customer order?

> **Screenshot missing:** OPT Tree of `Online_Customer_Order_v0`.

## Step 3: Create an EHR

Every composition belongs to an EHR, the record of one person. Here, that person is a pizza customer.

1. Open **EHR Browser** and click **New EHR**.
2. Leave the optional fields empty and click **Create EHR**.
3. Copy the EHR ID that appears and keep it somewhere. You need it in steps 4 and 7.

**Check:** the ID is a long code such as `7fab0168-e79f-456f-b271-02050dabaa43`. The server generated it, and it contains nothing about the person.

## Step 4: Record two orders and two reviews

The app builds a data entry form from the template. Nobody programmed a pizza form: the fields and choices come from the model.

1. In **Templates**, click **New Composition** next to `Online_Customer_Order_v0`.
2. Select your EHR and enter a composer name, for example your own. The composer is whoever wrote the record.
3. Fill in order 1 from the table below and click **Create Composition**.
4. The stored composition opens. On the **Versions** tab, copy the part of its ID before the first `::`. This is your **Order ID**.
5. Click **New Composition** next to `Customer_Review_v0`, select the same EHR, and enter the review for order 1 with that Order ID.
6. Repeat for order 2.

| Field | Order 1 | Order 2 |
| --- | --- | --- |
| Customer Name | Jordi | Marta |
| Delivery Street AND Number | Carrer Major 234 | Carrer Major 234 |
| Contact Phone | +34 612 345 678 | +34 698 765 432 |
| Pizza Name | Semantic Quattro | Archetype Supreme |
| Size | Large | Medium |
| Special Kitchen Notes | No gluten | (leave empty) |
| Topping Name, Amount | Mushrooms, Double | Jalapeños, Regular |
| **Review:** Satisfaction Rating | 2 | 5 |
| **Review:** Recommend to a Friend? | No | Yes |
| **Review:** Customer Feedback | I don’t like mushrooms. | The best pizza I ever had! |

*Recommend to a Friend?* starts with a dash, which means not answered, and openEHR treats that differently from “No”. Click the box once for Yes and twice for No (an empty box).

**Check:** your EHR in the **EHR Browser** now lists four compositions.

> **Screenshot missing:** the generated form for order 1.

## Step 5: See what was stored

Open order 1 from the EHR Browser and compare three views of the same data:

- **Pretty** shows readable labels, as a clinician would name them. Expand an item such as *Pizza Name* to see its value.
- **JSON** shows the canonical format from section 9.3 of the guide. Look for `archetype_details`, `composer` and `content`.
- **FLAT** shows one line per value, a compact format many developers prefer.

Now click **Show Paths** and type `pizza_name` in the filter box. The line marked **AQL** is the address of that item inside the composition. Step 7 uses these paths, with `/value` added to get the text.

**Check:** find “Semantic Quattro” in all three views. In JSON it comes with a code, `at0012`. Software relies on the code, so the label can be translated safely.

## Step 6: Change a record without losing history

A health record must show what was known at any time, so a CDR never overwrites data.

1. In the EHR Browser, open the review for order 1 (the older of the two reviews) and click **Edit composition** (the pencil).
2. Change the rating from 2 to 3 and click **Update Composition**.
3. Open the **Versions** tab.

**Check:** there are two versions, one ending in `::1` and one in `::2`. Click **View version** on the first: it still holds the rating 2.

> **Screenshot missing:** Versions tab with two versions.

## Step 7: Ask questions with AQL

AQL, the Archetype Query Language, finds values by their place in the clinical model. The same query works on any server that supports the archetype and the AQL features it uses.

Open **AQL Runner** and paste the query below. Replace `YOUR-EHR-ID` with the ID from step 3, then click **Run**.

**Which pizza was in each order?**

```sql
SELECT
  c/uid/value AS order_id,
  c/content[openEHR-EHR-INSTRUCTION.pizza_order.v0]/activities[at0001]/description[at0002]/items[at0004]/value/value AS pizza_name
FROM EHR e
CONTAINS COMPOSITION c
WHERE e/ehr_id/value = 'YOUR-EHR-ID'
  AND c/archetype_details/template_id/value = 'Online_Customer_Order_v0'
```

Read it from the bottom up: take my EHR, keep the compositions made with the order template, and return two values from each.

Both queries are also in a [collection you can import](/open.html?action=open-collection&url=https://raw.githubusercontent.com/platzhersh/openehr-explorer/main/examples/beginners-guide/openehr-explorer.json&src=guide). Replace `YOUR-EHR-ID` there too.

**How was each order rated?**

```sql
SELECT
  c/content[openEHR-EHR-EVALUATION.customer_review.v0]/protocol[at0001]/items[at0002]/value/id AS order_id,
  c/content[openEHR-EHR-EVALUATION.customer_review.v0]/data[at0003]/items[at0005]/value/magnitude AS rating
FROM EHR e
CONTAINS COMPOSITION c
WHERE e/ehr_id/value = 'YOUR-EHR-ID'
  AND c/archetype_details/template_id/value = 'Customer_Review_v0'
```

Match the two results by order ID. The first query returns the full version ID, so compare the part before `::`.

**Check:** Archetype Supreme is rated 5. Semantic Quattro is rated 3, because AQL returns the latest version by default.

**Your turn:** change the first query to return the pizza size as well. Choose `Online_Customer_Order_v0` as the **Context Template** to get path suggestions while you type.

<details>
<summary>Solution</summary>

Add a comma after `pizza_name`, then this line:

```sql
c/content[openEHR-EHR-INSTRUCTION.pizza_order.v0]/activities[at0001]/description[at0002]/items[at0005]/value/value AS size
```

</details>

## Step 8: Look behind the buttons

Every click so far sent a REST request, the same kind the guide sends with Postman. The **Request Inspector** at the bottom of the window lists them all. Open it with Ctrl+Shift+I (Cmd+Shift+I on a Mac).

1. Find the POST request that ran your query (the newest requests are at the top), and read its body and response.
2. Find the PUT request from step 6. Its `If-Match` header names the version you were editing, so two people cannot overwrite each other’s changes. On EHRbase 2.7.0 you see two: the first is refused with 400 because this version does not accept the quotes the standard puts around the version ID, and the app sends it again without them.
3. On a request’s **Request** tab, under **Copy as code**, copy it as curl, Python or JavaScript to use it in your own program.

The list covers the current session only. If you restarted the app, run a query or edit again first.

**Check:** which status code did creating a composition return, and which did your query return? Compare them with the guide’s *Expected Status*. Any code starting with 2 means success: the local EHRbase 2.7.0 answers `204 No Content` for a new composition, where the guide expects `201 Created`.

## If something goes wrong

| What you see | Likely cause | What to do |
| --- | --- | --- |
| 401 Unauthorized | Wrong username or password | Edit the server in **Servers** and test the connection again |
| Template already exists | Someone uploaded it before you | Cancel and use the existing template |
| 400 or 422 when saving | A value breaks a rule in the template | Read the server’s response in the Request Inspector |
| Your EHR has disappeared | The sandbox was reset | Start again from step 2 |
| A query returns no rows | Wrong EHR ID or template ID | Check both for typing errors |

## Where to go next

- **Add the third template.** Upload `Kitchen_And_Delivery_Tracker_v0.opt` and query the preparation status, as in *AQL 2* of the guide.
- **Try a clinical model.** Repeat steps 2 to 7 with a blood pressure template and invented readings.
- **Finish the guide.** Part 4 covers stored queries, terminologies and FHIR.
- **Ask the community.** The [openEHR forum](https://discourse.openehr.org) welcomes beginners.

## Credits

The pizza example, its templates, the sample data and the two AQL queries come from [A Total Beginner’s Guide to openEHR Clinical Knowledge Modelling](https://github.com/martinkochdesign/a-total-beginners-guide-to-openehr-clinical-knowledge-modelling) by Dr Martin Koch (Apache License 2.0). The queries are adapted: the EHR ID and template ID are written into the text.

[openEHR Explorer](https://openehr-explorer.dev) is free and open source (Apache License 2.0). It is an independent project, and its maintainer wrote this tutorial.
