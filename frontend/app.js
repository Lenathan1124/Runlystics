
// LOCAL ARRAY (frontend state)

const expenses = [];


// GET ELEMENTS FROM HTML

const expenseNameInput = document.getElementById("expenseName");
const amountInput = document.getElementById("amount");
const categoryInput = document.getElementById("category");
const addExpenseBtn = document.getElementById("addExpenseBtn");
const filterCategory = document.getElementById("filterCategory");
const expenseList = document.getElementById("expenseList");
const expenseChartCanvas = document.getElementById("expenseChart");

// Chart variable so we can update it later
let expenseChart = null;


// LOAD DATA FROM BACKEND

async function loadExpenses() {
  try {
    // GET request to backend
    const response = await fetch("/expenses");

    if (!response.ok) {
      throw new Error("Failed to load expenses");
    }

    // Convert JSON → JS object
    const data = await response.json();

    // Replace local array
    expenses.length = 0;
    expenses.push(...data);

    // Show on screen
    renderExpenses();

  } catch (error) {
    console.error("Error loading expenses:", error);
  }
}


// ADD EXPENSE

async function addExpense() {

  // Get user input
  const name = expenseNameInput.value.trim();
  const amount = parseFloat(amountInput.value);
  const category = categoryInput.value;

  // Validate inputs
  if (!name || isNaN(amount) || !category) {
    alert("Please fill out all fields.");
    return;
  }

  // Create object to send
  const newExpense = { name, amount, category };

  try {
    // Send POST request to backend
    const response = await fetch("/expenses", {
      method: "POST",
      headers: {
        "Content-Type": "application/json"
      },
      body: JSON.stringify(newExpense)
    });

    if (!response.ok) {
      throw new Error("Failed to save expense");
    }

    // Get saved expense (with id from DB)
    const savedExpense = await response.json();

    // Add to frontend array
    expenses.unshift(savedExpense);

    // Clear inputs
    expenseNameInput.value = "";
    amountInput.value = "";
    categoryInput.value = "";

    // Update UI
    renderExpenses();

  } catch (error) {
    console.error("Error saving expense:", error);
  }
}


// DELETE EXPENSE

async function deleteExpense(id) {
  try {
    // Send DELETE request
    const response = await fetch(`/expenses/${id}`, {
      method: "DELETE"
    });

    if (!response.ok) {
      throw new Error("Failed to delete expense");
    }

    // Remove from local array
    const index = expenses.findIndex(exp => exp.id === id);
    if (index !== -1) {
      expenses.splice(index, 1);
    }

    // Update UI
    renderExpenses();

  } catch (error) {
    console.error("Error deleting expense:", error);
  }
}


// RENDER EXPENSE LIST

function renderExpenses() {

  // Clear existing list
  expenseList.innerHTML = "";

  // Get selected filter
  const selectedCategory = filterCategory.value;

  // Filter logic
  const filteredExpenses =
    selectedCategory === "All"
      ? expenses
      : expenses.filter(exp => exp.category === selectedCategory);

  // Loop through and display
  filteredExpenses.forEach(expense => {

    const li = document.createElement("li");

    li.innerHTML = `
      ${expense.name} - $${Number(expense.amount).toFixed(2)} (${expense.category})
      <button type="button" onclick="deleteExpenseById(${expense.id})">
        Delete
      </button>
    `;

    expenseList.appendChild(li);
  });

  // Update chart
  updateChart();
}


// UPDATE PIE CHART

function updateChart() {

  // Initialize totals
  const categoryTotals = {
    Food: 0,
    Bills: 0,
    Transportation: 0,
    Leisure: 0,
    Savings: 0
  };

  // Sum expenses
  expenses.forEach(exp => {
    if (categoryTotals.hasOwnProperty(exp.category)) {
      categoryTotals[exp.category] += Number(exp.amount);
    }
  });

  // Convert to arrays
  const labels = Object.keys(categoryTotals);
  const data = Object.values(categoryTotals);

  const ctx = expenseChartCanvas.getContext("2d");

  // Destroy old chart
  if (expenseChart) {
    expenseChart.destroy();
  }

  // Create new chart
  expenseChart = new Chart(ctx, {
    type: "pie",
    data: {
      labels,
      datasets: [
        {
          label: "Spending by Category",
          data
        }
      ]
    }
  });
}


// HELPER FOR DELETE BUTTON

function deleteExpenseById(id) {
  deleteExpense(id);
}


// EVENT LISTENERS


// Button click → add expense
addExpenseBtn.addEventListener("click", addExpense);

// Filter change → re-render list
filterCategory.addEventListener("change", renderExpenses);

// Make function accessible to HTML
window.deleteExpenseById = deleteExpenseById;

// Load data when page starts
loadExpenses();