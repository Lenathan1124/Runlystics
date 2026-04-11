const API_URL = "http://127.0.0.1:3000/expenses";

const form = document.getElementById("expense-form");
const expenseList = document.getElementById("expense-list");

async function loadExpenses() {
  const response = await fetch(API_URL);
  const expenses = await response.json();

  expenseList.innerHTML = "";

  expenses.forEach((expense) => {
    const li = document.createElement("li");
    li.textContent = `${expense.name} - $${expense.amount} (${expense.category ?? "No category"})`;
    expenseList.appendChild(li);
  });
}

form.addEventListener("submit", async (e) => {
  e.preventDefault();

  const name = document.getElementById("name").value;
  const amount = parseFloat(document.getElementById("amount").value);
  const category = document.getElementById("category").value;

  const newExpense = {
    name,
    amount,
    category,
    created_at: null,
    id: null
  };

  await fetch(API_URL, {
    method: "POST",
    headers: {
      "Content-Type": "application/json"
    },
    body: JSON.stringify(newExpense)
  });

  form.reset();
  loadExpenses();
});

loadExpenses();